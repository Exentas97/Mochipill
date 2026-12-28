use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fs::File;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::randr::{self, ConnectionExt as _};
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xfixes::{self, ConnectionExt as _};
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event as Sent;
use x11rb::resource_manager;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{CURRENT_TIME, NONE};

use island::features::chime;
use island::model::Update;
use island::platform::draw::{Canvas, Result};
use island::platform::x::X;
use island::platform::{power, system};
use island::ui::layout::{fitting, Rect, CANVAS_W};

use crate::app::{App, Event};
use crate::menu::Menu;

const LEFT: u8 = 1;
const RIGHT: u8 = 3;
const UP: u8 = 4;
const DOWN: u8 = 5;
// copied texts longer than this are not for a small list
const MAX_CLIP: usize = 200_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    // below the bar of the desktop
    pub top: i32,
    pub dpi: u32,
    pub frame: f64,
}

// a window you can see through, which nothing else covers
pub struct Glass {
    x: Rc<X>,
    pub id: u32,
    gc: Gcontext,
    size: Cell<(u16, u16)>,
    // what it shows now, so only new rows are sent
    shown: RefCell<Vec<u8>>,
    next: RefCell<Vec<u8>>,
}

impl Glass {
    pub fn new(x: &Rc<X>, events: EventMask) -> Result<Self> {
        let conn = &x.conn;
        let screen = &conn.setup().roots[x.screen];
        let deep = screen.allowed_depths.iter().find(|d| d.depth == 32);
        let visual = deep.and_then(|d| {
            let clear =
                |v: &&Visualtype| v.class == VisualClass::TRUE_COLOR && v.red_mask == 0xff_0000;
            d.visuals.iter().find(clear)
        });
        let visual = visual.ok_or("this screen cannot show through")?.visual_id;
        let (id, colors, gc) = (
            conn.generate_id()?,
            conn.generate_id()?,
            conn.generate_id()?,
        );
        conn.create_colormap(ColormapAlloc::NONE, colors, x.root, visual)?;
        let look = CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            .colormap(colors)
            .override_redirect(1)
            .event_mask(events | EventMask::EXPOSURE);
        let class = WindowClass::INPUT_OUTPUT;
        conn.create_window(32, id, x.root, 0, 0, 1, 1, 0, class, visual, &look)?;
        conn.create_gc(gc, id, &CreateGCAux::new().graphics_exposures(0))?;
        let atoms = &x.atoms;
        let (replace, string) = (PropMode::REPLACE, AtomEnum::STRING);
        conn.change_property8(
            replace,
            id,
            atoms.WM_CLASS,
            string,
            b"mochipill\0Mochipill\0",
        )?;
        conn.change_property8(
            replace,
            id,
            atoms._NET_WM_NAME,
            atoms.UTF8_STRING,
            b"Mochipill",
        )?;
        let kind = [atoms._NET_WM_WINDOW_TYPE_NOTIFICATION];
        conn.change_property32(
            replace,
            id,
            atoms._NET_WM_WINDOW_TYPE,
            AtomEnum::ATOM,
            &kind,
        )?;
        Ok(Self {
            x: x.clone(),
            id,
            gc,
            size: Cell::new((1, 1)),
            shown: RefCell::default(),
            next: RefCell::default(),
        })
    }

    pub fn place(&self, x: i32, y: i32, width: i32, height: i32) -> Result<()> {
        let (width, height) = (width.max(1) as u16, height.max(1) as u16);
        let place = ConfigureWindowAux::new()
            .x(x)
            .y(y)
            .width(u32::from(width))
            .height(u32::from(height))
            .stack_mode(StackMode::ABOVE);
        self.x.conn.configure_window(self.id, &place)?;
        self.size.set((width, height));
        self.shown.borrow_mut().clear();
        Ok(())
    }

    pub fn raise(&self) {
        let up = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
        let _ = self.x.conn.configure_window(self.id, &up);
    }

    pub fn show(&self) {
        let _ = self.x.conn.map_window(self.id);
    }

    pub fn hide(&self) {
        let _ = self.x.conn.unmap_window(self.id);
        self.shown.borrow_mut().clear();
    }

    // clicks outside of this go to whatever is behind
    pub fn catch(&self, areas: &[Rectangle]) -> Result<()> {
        let order = ClipOrdering::UNSORTED;
        let (set, input) = (shape::SO::SET, shape::SK::INPUT);
        self.x
            .conn
            .shape_rectangles(set, input, order, self.id, 0, 0, areas)?;
        Ok(())
    }

    // moved up by some rows, and as see-through as `seen` says
    pub fn present(&self, pixels: &[u8], up: usize, seen: f32) -> Result<()> {
        let (width, height) = self.size.get();
        let stride = usize::from(width) * 4;
        let next = &mut *self.next.borrow_mut();
        let shown = &mut *self.shown.borrow_mut();
        compose(pixels, stride, usize::from(height), up, seen, next);
        if let Some((first, last)) = changed_rows(shown, next, stride) {
            self.send(next, first, last)?;
            std::mem::swap(shown, next);
        }
        self.x.conn.flush()?;
        Ok(())
    }

    fn send(&self, pixels: &[u8], first: usize, last: usize) -> Result<()> {
        let width = self.size.get().0;
        let stride = usize::from(width) * 4;
        self.x.conn.put_image(
            ImageFormat::Z_PIXMAP,
            self.id,
            self.gc,
            width,
            (last - first) as u16,
            0,
            first as i16,
            0,
            32,
            &pixels[first * stride..last * stride],
        )?;
        Ok(())
    }

    fn send_again(&self) {
        let shown = self.shown.borrow();
        let rows = shown.len() / (usize::from(self.size.get().0) * 4);
        if rows > 0 {
            let _ = self.send(&shown, 0, rows);
        }
    }
}

impl Drop for Glass {
    fn drop(&mut self) {
        let _ = self.x.conn.free_gc(self.gc);
        let _ = self.x.conn.destroy_window(self.id);
        let _ = self.x.conn.flush();
    }
}

fn compose(from: &[u8], stride: usize, rows: usize, up: usize, seen: f32, to: &mut Vec<u8>) {
    to.clear();
    let start = (up * stride).min(from.len());
    let end = ((up + rows) * stride).min(from.len());
    let share = (seen.clamp(0.0, 1.0) * 256.0) as u32;
    if share == 256 {
        to.extend_from_slice(&from[start..end]);
    } else {
        let faded = |v: &u8| ((u32::from(*v) * share) >> 8) as u8;
        to.extend(from[start..end].iter().map(faded));
    }
    to.resize(rows * stride, 0);
}

fn changed_rows(old: &[u8], new: &[u8], stride: usize) -> Option<(usize, usize)> {
    let rows = new.len() / stride;
    if old.len() != new.len() {
        return Some((0, rows));
    }
    let differs = |row: &usize| {
        let place = row * stride..(row + 1) * stride;
        old[place.clone()] != new[place]
    };
    let first = (0..rows).find(differs)?;
    let last = (first..rows).rev().find(differs)?;
    Some((first, last + 1))
}

// shared by the threads that have something to tell
struct Bell {
    pipe: OwnedFd,
    events: Mutex<Vec<Event>>,
}

impl Bell {
    fn ring(&self) {
        // a full pipe wakes just as well
        unsafe { libc::write(self.pipe.as_raw_fd(), [1u8].as_ptr().cast(), 1) };
    }

    fn tell(&self, event: Event) {
        self.events.lock().unwrap().push(event);
        self.ring();
    }
}

struct Inner {
    x: Rc<X>,
    glass: Glass,
    screen: Cell<Screen>,
    bell: Arc<Bell>,
    woken: OwnedFd,
    pointer: Cell<Option<(f32, f32)>>,
    held: Cell<bool>,
    through: Cell<bool>,
    caught: Cell<Option<[i32; 4]>>,
    menu_open: Cell<bool>,
    quitting: Cell<bool>,
    // the last text someone copied, and the one we offer
    copied: RefCell<Option<String>>,
    offered: RefCell<String>,
    time: Cell<Timestamp>,
}

#[derive(Clone)]
pub struct Window(Rc<Inner>);

impl Window {
    fn open() -> Result<Self> {
        let x = Rc::new(X::connect()?);
        let conn = &x.conn;
        conn.randr_query_version(1, 5)?.reply()?;
        conn.shape_query_version()?.reply()?;
        conn.xfixes_query_version(5, 0)?.reply()?;
        let glass = Glass::new(
            &x,
            EventMask::POINTER_MOTION
                | EventMask::ENTER_WINDOW
                | EventMask::LEAVE_WINDOW
                | EventMask::BUTTON_PRESS
                | EventMask::BUTTON_RELEASE,
        )?;
        let root = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
        conn.change_window_attributes(x.root, &root)?;
        conn.randr_select_input(x.root, randr::NotifyMask::SCREEN_CHANGE)?;
        let new_owner = xfixes::SelectionEventMask::SET_SELECTION_OWNER;
        conn.xfixes_select_selection_input(glass.id, x.atoms.CLIPBOARD, new_owner)?;
        glass.catch(&[])?;
        let (woken, pipe) = pipe()?;
        let screen = find_screen(&x)?;
        let window = Self(Rc::new(Inner {
            x,
            glass,
            screen: Cell::new(screen),
            bell: Arc::new(Bell {
                pipe,
                events: Mutex::default(),
            }),
            woken,
            pointer: Cell::new(None),
            held: Cell::new(false),
            through: Cell::new(false),
            caught: Cell::new(None),
            menu_open: Cell::new(false),
            quitting: Cell::new(false),
            copied: RefCell::default(),
            offered: RefCell::default(),
            time: Cell::new(CURRENT_TIME),
        }));
        window.settle()?;
        Ok(window)
    }

    fn settle(&self) -> Result<()> {
        let screen = self.0.screen.get();
        let (width, height) = canvas_size(screen.dpi);
        let left = screen.x + (screen.w - width) / 2;
        self.0.caught.set(None);
        self.0.glass.place(left, screen.top, width, height)
    }

    // for other threads, when they have something new
    pub fn waker(&self) -> impl Fn() + Send + Clone + 'static {
        let bell = self.0.bell.clone();
        move || bell.tell(Event::Refresh)
    }

    pub fn find_place(&mut self) -> Result<()> {
        self.0.screen.set(find_screen(&self.0.x)?);
        self.settle()
    }

    pub fn dpi(&self) -> u32 {
        self.0.screen.get().dpi
    }

    // measured like the layout, from the corner of the canvas
    pub fn pointer(&self) -> Option<(f32, f32)> {
        let scale = 96.0 / self.dpi() as f32;
        self.0.pointer.get().map(|(x, y)| (x * scale, y * scale))
    }

    // x11 does this by itself while a button is down
    pub fn hold_pointer(&self, _on: bool) {}

    pub fn copied(&self) -> Result<Option<String>> {
        Ok(self.0.copied.borrow_mut().take())
    }

    pub fn copy(&self, text: &str) {
        *self.0.offered.borrow_mut() = text.to_owned();
        let clipboard = self.0.x.atoms.CLIPBOARD;
        let conn = &self.0.x.conn;
        let _ = conn.set_selection_owner(self.0.glass.id, clipboard, self.0.time.get());
        let _ = conn.flush();
    }

    pub fn ask_for_city(&self) {
        let bell = self.0.bell.clone();
        // on its own thread, so the island keeps moving
        std::thread::spawn(move || {
            if let Some(place) = crate::menu::ask_for_city() {
                bell.tell(Event::CityChosen(place));
            }
        });
    }

    pub fn is_covered(&self) -> bool {
        let x = &self.0.x;
        // others may have come on top since the last look
        if !self.0.menu_open.get() {
            self.0.glass.raise();
        }
        let Some(window) = x.active().filter(|w| x.is_full_screen(*w)) else {
            return false;
        };
        let place = || -> Result<Rect> {
            let size = x.conn.get_geometry(window)?.reply()?;
            let at = x
                .conn
                .translate_coordinates(window, x.root, 0, 0)?
                .reply()?;
            Ok(Rect {
                x: f32::from(at.dst_x),
                y: f32::from(at.dst_y),
                w: f32::from(size.width),
                h: f32::from(size.height),
            })
        };
        let screen = self.0.screen.get();
        let middle = (screen.x + screen.w / 2, screen.y + screen.h / 2);
        place().is_ok_and(|r| r.contains((middle.0 as f32, middle.1 as f32)))
    }

    pub fn let_clicks_through(&self, on: bool) {
        self.0.through.set(on);
        self.0.caught.set(None);
        if on {
            let _ = self.0.glass.catch(&[]);
        }
    }

    pub fn show(&self) {
        self.0.glass.show();
    }

    pub fn hide(&self) {
        self.0.glass.hide();
    }

    pub fn quit(&self) {
        self.0.quitting.set(true);
    }

    pub fn beep(&self) {
        chime::play();
    }

    // moved up by `hidden`, and as see-through as `seen` says
    pub fn present(&self, canvas: &Canvas, pill: Rect, hidden: f32, seen: f32) -> Result<()> {
        let scale = self.dpi() as f32 / 96.0;
        if !self.0.through.get() {
            let top = ((pill.y - hidden) * scale).max(0.0);
            let area = [pill.x * scale, top, pill.w * scale, pill.h * scale];
            let area = area.map(|side| side.ceil() as i32);
            if self.0.caught.replace(Some(area)) != Some(area) {
                let [x, y, width, height] = area;
                self.0.glass.catch(&[Rectangle {
                    x: x as i16,
                    y: y as i16,
                    width: width as u16,
                    height: height as u16,
                }])?;
            }
        }
        let up = (hidden * scale).max(0.0) as usize;
        self.0.glass.present(canvas.pixels(), up, seen)
    }

    fn hear(&self, sent: &Sent, events: &mut Vec<Event>) -> Result<()> {
        let inner = &*self.0;
        let (x, own) = (&inner.x, inner.glass.id);
        let place = |x: i16, y: i16| inner.pointer.set(Some((f32::from(x), f32::from(y))));
        match sent {
            Sent::MotionNotify(e) if e.event == own => {
                place(e.event_x, e.event_y);
                events.push(Event::PointerMoved);
            }
            Sent::EnterNotify(e) if e.event == own => {
                place(e.event_x, e.event_y);
                events.push(Event::PointerMoved);
            }
            // someone else took the pointer away
            Sent::LeaveNotify(e) if e.event == own && e.mode == NotifyMode::GRAB => {
                inner.pointer.set(None);
                inner.held.set(false);
                events.push(Event::Released);
            }
            Sent::LeaveNotify(e) if e.event == own && !inner.held.get() => {
                inner.pointer.set(None);
                events.push(Event::PointerMoved);
            }
            Sent::ButtonPress(e) if e.event == own => {
                place(e.event_x, e.event_y);
                inner.time.set(e.time);
                match e.detail {
                    LEFT => {
                        inner.held.set(true);
                        events.push(Event::Press);
                    }
                    UP => events.push(Event::Scroll(1.0)),
                    DOWN => events.push(Event::Scroll(-1.0)),
                    _ => {}
                }
            }
            Sent::ButtonRelease(e) if e.event == own => {
                place(e.event_x, e.event_y);
                inner.time.set(e.time);
                if e.detail == LEFT {
                    inner.held.set(false);
                    events.push(Event::Click);
                }
            }
            Sent::Expose(e) if e.window == own && e.count == 0 => inner.glass.send_again(),
            Sent::RandrScreenChangeNotify(_) => self.look_again(events),
            Sent::PropertyNotify(e) if e.window == x.root && e.atom == x.atoms._NET_WORKAREA => {
                self.look_again(events);
            }
            Sent::XfixesSelectionNotify(e) if e.owner != own && e.owner != NONE => {
                self.ask_clip(x.atoms.TARGETS)?;
            }
            Sent::SelectionNotify(e) if e.requestor == own && e.property != NONE => {
                self.read_clip(e.target, events)?;
            }
            Sent::SelectionRequest(e) => self.give_clip(e)?,
            _ => {}
        }
        Ok(())
    }

    fn look_again(&self, events: &mut Vec<Event>) {
        let new = find_screen(&self.0.x);
        if new.is_ok_and(|new| new != self.0.screen.get()) {
            events.push(Event::DisplayChanged);
        }
    }

    fn ask_clip(&self, target: Atom) -> Result<()> {
        let atoms = &self.0.x.atoms;
        let (from, to) = (atoms.CLIPBOARD, atoms.MOCHIPILL_CLIP);
        let conn = &self.0.x.conn;
        conn.convert_selection(self.0.glass.id, from, target, to, CURRENT_TIME)?;
        Ok(())
    }

    // first which kinds there are, then the text
    fn read_clip(&self, target: Atom, events: &mut Vec<Event>) -> Result<()> {
        let (x, own) = (&self.0.x, self.0.glass.id);
        let atoms = &x.atoms;
        let found = x.property(own, atoms.MOCHIPILL_CLIP)?;
        x.conn.delete_property(own, atoms.MOCHIPILL_CLIP)?;
        if target == atoms.TARGETS {
            let kinds: Vec<Atom> = found.value32().into_iter().flatten().collect();
            let secret = kinds.contains(&atoms.PASSWORD);
            if !secret && kinds.contains(&atoms.UTF8_STRING) {
                self.ask_clip(atoms.UTF8_STRING)?;
            }
        } else if found.type_ != atoms.INCR && found.value.len() < MAX_CLIP {
            let text = String::from_utf8_lossy(&found.value).into_owned();
            *self.0.copied.borrow_mut() = Some(text);
            events.push(Event::Copied);
        }
        Ok(())
    }

    // another app wants what we copied
    fn give_clip(&self, e: &SelectionRequestEvent) -> Result<()> {
        let x = &self.0.x;
        let atoms = &x.atoms;
        // old apps leave it out
        let to = if e.property == NONE {
            e.target
        } else {
            e.property
        };
        let mode = PropMode::REPLACE;
        let texts = [atoms.UTF8_STRING, atoms.PLAIN, atoms.STRING];
        let property = if e.target == atoms.TARGETS {
            let kinds = [atoms.TARGETS, texts[0], texts[1], texts[2]];
            x.conn
                .change_property32(mode, e.requestor, to, AtomEnum::ATOM, &kinds)?;
            to
        } else if texts.contains(&e.target) {
            let text = self.0.offered.borrow();
            x.conn
                .change_property8(mode, e.requestor, to, e.target, text.as_bytes())?;
            to
        } else {
            NONE
        };
        let answer = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: e.time,
            requestor: e.requestor,
            selection: e.selection,
            target: e.target,
            property,
        };
        x.conn
            .send_event(false, e.requestor, EventMask::NO_EVENT, answer)?;
        x.conn.flush()?;
        Ok(())
    }

    // until something happens or the time is over
    fn sleep(&self, wait: Duration) {
        let _ = self.0.x.conn.flush();
        let ready = |fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let woken = self.0.woken.as_raw_fd();
        let mut both = [ready(self.0.x.conn.stream().as_raw_fd()), ready(woken)];
        let time = libc::timespec {
            tv_sec: wait.as_secs() as _,
            tv_nsec: wait.subsec_nanos() as _,
        };
        let mut bytes = [0u8; 64];
        unsafe {
            libc::ppoll(both.as_mut_ptr(), 2, &time, std::ptr::null());
            while libc::read(woken, bytes.as_mut_ptr().cast(), bytes.len()) > 0 {}
        }
    }
}

fn canvas_size(dpi: u32) -> (i32, i32) {
    let scale = dpi as f32 / 96.0;
    let side = |length: f32| (length * scale).ceil() as i32;
    (side(CANVAS_W), side(island::ui::layout::CANVAS_H))
}

fn pipe() -> Result<(OwnedFd, OwnedFd)> {
    let mut ends = [0; 2];
    if unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) })
}

fn find_screen(x: &X) -> Result<Screen> {
    let conn = &x.conn;
    let root = &conn.setup().roots[x.screen];
    let monitors = conn.randr_get_monitors(x.root, true)?.reply()?.monitors;
    let first = monitors.iter().find(|m| m.primary).or(monitors.first());
    let (left, y, w, h) = first.map_or((0, 0, root.width_in_pixels, root.height_in_pixels), |m| {
        (m.x, m.y, m.width, m.height)
    });
    let (y, h) = (i32::from(y), i32::from(h));
    // x, y, width and height of each desktop
    let work = x.numbers(x.root, x.atoms._NET_WORKAREA);
    let work = work.get(1).map_or(y, |top| *top as i32);
    let resources = resource_manager::new_from_default(conn)?;
    let dpi = resources.get_value::<f32>("Xft.dpi", "").ok().flatten();
    let output = first.and_then(|m| m.outputs.first().copied());
    let rate = output.and_then(|output| refresh_rate(x, output).ok());
    Ok(Screen {
        x: i32::from(left),
        y,
        w: i32::from(w),
        h,
        top: if (y..y + h / 4).contains(&work) {
            work
        } else {
            y
        },
        dpi: fitting(dpi.unwrap_or(96.0).clamp(96.0, 384.0) as u32, w.into()),
        frame: 1.0 / rate.filter(|r| (30.0..500.0).contains(r)).unwrap_or(60.0),
    })
}

fn refresh_rate(x: &X, output: randr::Output) -> Result<f64> {
    let conn = &x.conn;
    let all = conn.randr_get_screen_resources_current(x.root)?.reply()?;
    let output = conn
        .randr_get_output_info(output, all.config_timestamp)?
        .reply()?;
    let crtc = conn
        .randr_get_crtc_info(output.crtc, all.config_timestamp)?
        .reply()?;
    let mode = all.modes.iter().find(|m| m.id == crtc.mode);
    let mode = mode.ok_or("the screen is off")?;
    let dots = f64::from(mode.htotal) * f64::from(mode.vtotal);
    Ok(f64::from(mode.dot_clock) / dots.max(1.0))
}

// none if it runs already
fn only_one() -> Result<Option<File>> {
    let folder = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into());
    let name = format!("mochipill-{}.lock", unsafe { libc::getuid() });
    let file = File::create(std::path::PathBuf::from(folder).join(name))?;
    let free = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0;
    Ok(free.then_some(file))
}

pub fn run() -> Result<()> {
    let Some(_only) = only_one()? else {
        return Ok(());
    };
    let window = Window::open()?;
    let inner = window.0.clone();
    let mut app = App::new(window.clone())?;
    let bell = inner.bell.clone();
    power::when_locked(move || bell.tell(Event::Locked));
    let mut menu: Option<Menu> = None;
    let mut waiting = VecDeque::new();
    let mut frame_began = system::now();
    while !inner.quitting.get() {
        while let Some(sent) = inner.x.conn.poll_for_event()? {
            waiting.push_back(sent);
        }
        let mut events = std::mem::take(&mut *inner.bell.events.lock().unwrap());
        while let Some(sent) = waiting.pop_front() {
            if let Some(menu) = &mut menu {
                menu.hear(&sent);
                // the island waits until the menu is done
                if matches!(sent, Sent::ButtonPress(_) | Sent::ButtonRelease(_)) {
                    continue;
                }
            } else if let Sent::ButtonRelease(e) = &sent {
                if e.event == inner.glass.id && e.detail == RIGHT {
                    let update = app.model.update == Update::Ready;
                    let at = (i32::from(e.root_x), i32::from(e.root_y));
                    let screen = inner.screen.get();
                    menu = Menu::open(&inner.x, screen, at, &app.model.settings, update).ok();
                    app.model.hold(menu.is_some());
                    inner.menu_open.set(menu.is_some());
                }
            }
            window.hear(&sent, &mut events)?;
        }
        for event in events {
            app.handle(event)?;
        }
        if let Some(shown) = &mut menu {
            shown.tick()?;
            if let Some(action) = shown.chosen.take() {
                app.act(action);
            }
            if shown.is_gone() {
                menu = None;
                app.model.hold(false);
                inner.menu_open.set(false);
            }
        }
        let wait = app.tick()?.filter(|_| menu.is_none());
        let now = system::now();
        let left = match wait {
            Some(wait) => f64::from(wait) / 1000.0,
            None => inner.screen.get().frame - (now - frame_began),
        };
        if left > 0.0 {
            window.sleep(Duration::from_secs_f64(left));
        }
        // the pointer can wake it early, that is no reason to draw more often
        if wait.is_none() {
            let left = inner.screen.get().frame - (system::now() - frame_began);
            if left > 0.0 {
                std::thread::sleep(Duration::from_secs_f64(left));
            }
        }
        frame_began = system::now();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rows_that_changed_are_sent() {
        let old = vec![0u8; 40];
        let mut new = old.clone();
        assert_eq!(changed_rows(&old, &new, 8), None);
        new[17] = 1;
        new[30] = 1;
        assert_eq!(changed_rows(&old, &new, 8), Some((2, 4)));
        assert_eq!(changed_rows(&[], &new, 8), Some((0, 5)));
    }

    #[test]
    fn sliding_away_leaves_empty_rows() {
        let from: Vec<u8> = (1..=6).flat_map(|row| [row * 10; 4]).collect();
        let mut to = Vec::new();
        compose(&from, 4, 6, 2, 1.0, &mut to);
        assert_eq!(to[..4], [30; 4]);
        assert_eq!(to[16..], [0; 8]);
        compose(&from, 4, 6, 0, 0.5, &mut to);
        assert_eq!(to[..4], [5; 4]);
        compose(&from, 4, 6, 99, 0.5, &mut to);
        assert_eq!(to, [0; 24]);
    }
}
