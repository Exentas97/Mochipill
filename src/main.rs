#![windows_subsystem = "windows"]

mod ask;
mod menu;

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Mutex;

use island::anim::{frame_time, Spring};
use island::apps;
use island::audio::{self, Audio};
use island::calls::Calls;
use island::chime;
use island::clipboard;
use island::downloads;
use island::inbox::{Inbox, PRIVACY};
use island::layout::{self, Control, CANVAS_W};
use island::media::{Command, MediaWatcher};
use island::model::{Model, Stats, Update, View};
use island::motion::Motion;
use island::power;
use island::render::Renderer;
use island::sensors::Sensors;
use island::settings::Settings;
use island::system::{self, CpuMeter};
use island::update::Updater;
use island::weather::{Forecast, Place};

use menu::{Action, Menu};

use windows::core::{w, Result};
use windows::Win32::Foundation::{
    GetLastError, COLORREF, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, HDC, HMONITOR,
    MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::DataExchange::AddClipboardFormatListener;
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetWindowLongPtrW, KillTimer,
    LoadCursorW, MsgWaitForMultipleObjects, PeekMessageW, PostMessageW, PostQuitMessage,
    RegisterClassW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, ShowWindow, TranslateMessage,
    UpdateLayeredWindow, GWL_EXSTYLE, IDC_ARROW, MB_ICONASTERISK, MSG, PM_REMOVE, QS_ALLINPUT,
    SHOW_WINDOW_CMD, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_APP, WM_CAPTURECHANGED,
    WM_CLIPBOARDUPDATE, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NULL, WM_QUIT, WM_RBUTTONUP, WM_TIMER, WM_WTSSESSION_CHANGE,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_POPUP, WTS_SESSION_LOCK,
};

const WM_WAKE: u32 = WM_APP + 1;
const WM_CITY: u32 = WM_APP + 8;
const INSTALL_TIMEOUT: f64 = 60.0;

const MENU_TIMER: usize = 1;
const CLIPBOARD_TRIES: u32 = 10;
static CHOSEN: Mutex<Option<Place>> = Mutex::new(None);
const MENU_WAIT: u32 = 10;

const JUST_SIGNED_IN: f64 = 180.0;
const IDLE_WAIT: u32 = 200;
const BARS_WAIT: u32 = 33;
const POINTER_WAIT: u32 = 50;

#[derive(Clone, Copy)]
enum Event {
    Refresh,
    PointerMoved,
    Press,
    Released,
    Click,
    Copied,
    CityChosen,
    Locked,
    Scroll(f32),
    DisplayChanged,
}

thread_local! {
    // window_proc can run in the middle of anything, so it only queues
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let event = match msg {
        WM_WAKE => Event::Refresh,
        WM_MOUSEMOVE => Event::PointerMoved,
        WM_CAPTURECHANGED => Event::Released,
        WM_LBUTTONDOWN => Event::Press,
        WM_LBUTTONUP => Event::Click,
        WM_CLIPBOARDUPDATE => Event::Copied,
        WM_CITY => Event::CityChosen,
        WM_WTSSESSION_CHANGE if wparam.0 == WTS_SESSION_LOCK as usize => Event::Locked,
        WM_MOUSEWHEEL => Event::Scroll(f32::from((wparam.0 >> 16) as i16) / 120.0),
        WM_DISPLAYCHANGE | WM_DPICHANGED => Event::DisplayChanged,
        WM_RBUTTONUP => {
            show_menu(hwnd);
            return LRESULT(0);
        }
        WM_TIMER => {
            let _ = frame();
            return LRESULT(0);
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    };
    EVENTS.with_borrow_mut(|events| events.push(event));
    LRESULT(0)
}

struct Placement {
    monitor: HMONITOR,
    dpi: u32,
    origin: POINT,
}

impl Placement {
    fn on_primary_monitor() -> Result<Self> {
        unsafe {
            let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            let (mut dpi, mut dpi_y) = (96, 96);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y)?;
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut info).ok()?;
            let width = (CANVAS_W * dpi as f32 / 96.0).ceil() as i32;
            let screen = info.rcMonitor;
            Ok(Self {
                monitor,
                dpi,
                origin: POINT {
                    x: screen.left + (screen.right - screen.left - width) / 2,
                    y: screen.top,
                },
            })
        }
    }
}

struct App {
    hwnd: HWND,
    place: Placement,
    renderer: Renderer,
    model: Model,
    media: MediaWatcher,
    audio: Audio,
    cpu: CpuMeter,
    updater: Updater,
    sensors: Sensors,
    forecast: Forecast,
    clipboard_tries: u32,
    downloads: Receiver<PathBuf>,
    inbox: Inbox,
    calls: Calls,
    update_seen: Option<[u32; 3]>,
    install_started: f64,
    motion: Motion,
    time: String,
    date: String,
    visible: bool,
    // 0 tucked away above the screen, 1 in place
    shown: Spring,
    quitting: bool,
    dirty: bool,
    last_frame: f64,
    next_slow_check: f64,
    next_clock: f64,
}

impl App {
    fn new(hwnd: HWND, place: Placement) -> Result<Self> {
        let raw = hwnd.0 as isize;
        unsafe {
            let _ = AddClipboardFormatListener(hwnd);
            let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        }
        let wake = move || unsafe {
            let _ = PostMessageW(HWND(raw as *mut _), WM_WAKE, WPARAM(0), LPARAM(0));
        };
        let mut model = Model::default();
        model.battery = system::battery();
        model.settings = Settings::load();
        let new_here = system::seconds_since_sign_in().is_some_and(|s| s < JUST_SIGNED_IN);
        if new_here && model.settings.greeting {
            model.greet(system::hour_and_minute().0, system::now());
        }
        let forecast = Forecast::start(wake);
        forecast.follow(model.settings.place.clone());
        let motion = Motion::new(View::Clock, model.room());
        Ok(Self {
            hwnd,
            renderer: Renderer::new(place.dpi)?,
            place,
            model,
            media: MediaWatcher::start(wake),
            audio: audio::watch(wake),
            cpu: CpuMeter::default(),
            updater: Updater::start(wake),
            sensors: Sensors::start(wake),
            forecast,
            clipboard_tries: 0,
            downloads: downloads::watch(wake),
            inbox: Inbox::start(wake),
            calls: Calls::start(wake),
            update_seen: None,
            install_started: 0.0,
            motion,
            time: String::new(),
            date: String::new(),
            visible: false,
            shown: Spring::gentle(0.0),
            quitting: false,
            dirty: true,
            last_frame: system::now(),
            next_slow_check: 0.0,
            next_clock: 0.0,
        })
    }

    fn pointer(&self) -> Option<(f32, f32)> {
        let mut p = POINT::default();
        unsafe { GetCursorPos(&mut p) }.ok()?;
        let scale = 96.0 / self.place.dpi as f32;
        Some((
            (p.x - self.place.origin.x) as f32 * scale,
            (p.y - self.place.origin.y) as f32 * scale,
        ))
    }

    fn handle(&mut self, event: Event) -> Result<()> {
        self.dirty = true;
        let now = system::now();
        match event {
            Event::Refresh => {
                self.model.set_media(self.media.current(), now);
                self.model.set_volume(self.audio.volume(), now);
                self.model.stats.sensors = self.sensors.readings();
                self.model.set_weather(self.forecast.now());
                self.model.set_call(self.calls.ringing());
                if let Some(message) = self.inbox.newest() {
                    let blocked = message.app == PRIVACY;
                    let old = blocked && self.model.settings.told_blocked;
                    if self.model.settings.notifications && !old {
                        self.model.received(message, now);
                    }
                    if blocked && !old {
                        self.model.settings.told_blocked = true;
                        self.model.settings.save();
                    }
                }
                if let Some(file) = self.downloads.try_iter().last() {
                    self.model.downloaded(file, now);
                }
                let version = self.updater.version();
                if version != self.update_seen && self.model.update != Update::Installing {
                    self.update_seen = version;
                    self.model.update = Update::Ready;
                }
            }
            Event::PointerMoved if self.motion.dragging => self.drag(now),
            Event::PointerMoved => {}
            Event::Press => self.press(now),
            Event::Released => self.motion.dragging = false,
            Event::Click => self.click(now),
            Event::CityChosen => {
                let mut settings = self.model.settings.clone();
                settings.place = CHOSEN.lock().unwrap().take();
                self.act(Action::Change(settings));
            }
            Event::Locked => {
                if self.model.settings.pause_when_locked && self.model.is_playing() {
                    self.media.send(Command::Pause);
                }
            }
            Event::Copied => self.clipboard_tries = CLIPBOARD_TRIES,
            Event::Scroll(steps) => self.scroll(steps, now),
            Event::DisplayChanged => {
                self.place = Placement::on_primary_monitor()?;
                self.renderer = Renderer::new(self.place.dpi)?;
            }
        }
        Ok(())
    }

    fn scroll(&mut self, steps: f32, now: f64) {
        let over = |p| self.motion.pill().contains(p);
        if !self.pointer().is_some_and(over) {
            return;
        }
        if let Some(volume) = self.model.scroll_volume(steps, now) {
            self.audio.set_volume(volume);
        }
    }

    fn press(&mut self, now: f64) {
        let Some(point) = self.pointer() else { return };
        let pill = layout::target(View::Volume, layout::USUAL);
        if self.motion.shows(View::Volume) && layout::over_volume_bar(pill, point) {
            self.motion.dragging = true;
            unsafe { SetCapture(self.hwnd) };
            self.drag(now);
        }
    }

    fn drag(&mut self, now: f64) {
        let Some((x, _)) = self.pointer() else { return };
        let level = layout::volume_at(layout::target(View::Volume, layout::USUAL), x);
        if let Some(volume) = self.model.change_volume(level, now) {
            self.audio.set_volume(volume);
        }
    }

    fn click(&mut self, now: f64) {
        if std::mem::take(&mut self.motion.dragging) {
            unsafe {
                let _ = ReleaseCapture();
            }
            return;
        }
        let Some(point) = self.pointer() else { return };
        // the glow catches clicks too
        if !self.motion.pill().contains(point) {
            return;
        }
        let pill = self.motion.pill();
        if self.motion.is_open() {
            let pages = self.model.pages();
            if let Some(i) = layout::tab_at(pill, pages.len(), point) {
                self.model.turn_to(pages[i]);
                return;
            }
        }
        if self.model.view() == View::Message {
            self.model.dismiss();
            if let Some(message) = self.model.message.clone() {
                std::thread::spawn(move || apps::show(&message.app, &message.title));
            }
            return;
        }
        if self.model.view() == View::Note {
            if let Some(file) = self.model.clickable().cloned() {
                std::thread::spawn(move || downloads::show_in_folder(&file));
                return;
            }
        }
        if let Some(spot) = self.model.spot_at(point) {
            self.model.press(spot, now);
            if let Some(text) = self.model.to_copy.take() {
                let _ = clipboard::write(self.hwnd, &text);
            }
            if let Some(reply) = self.model.reply.take() {
                self.calls.reply(reply);
            }
            if let Some(wish) = self.model.wish.take() {
                std::thread::spawn(move || power::run(wish));
            }
            return;
        }
        if self.model.view() == View::Update {
            if self.model.update == Update::Ready {
                self.install_started = now;
                self.model.update = if self.updater.install() {
                    Update::Installing
                } else {
                    Update::None
                };
            }
            return;
        }
        if self.model.view() == View::Call {
            return;
        }
        if self.model.view() != View::Player {
            self.model.expand();
            return;
        }
        let Some(media) = self.model.media.as_mut() else {
            return;
        };
        let command = match layout::hit(layout::content(View::Player), point) {
            Some(Control::Previous) => Command::Previous,
            Some(Control::Next) => Command::Next,
            Some(Control::PlayPause) => {
                media.position = media.position_at(now);
                media.sampled_at = now;
                media.playing = !media.playing;
                Command::PlayPause
            }
            Some(Control::Cover) => {
                let (app, title) = (media.app.clone(), media.title.clone());
                std::thread::spawn(move || apps::show(&app, &title));
                return;
            }
            Some(Control::Seek(fraction)) if media.can_seek && media.duration > 0.0 => {
                media.position = f64::from(fraction) * media.duration;
                media.sampled_at = now;
                Command::Seek(media.position)
            }
            _ => return,
        };
        self.media.send(command);
    }

    fn act(&mut self, action: Action) {
        self.dirty = true;
        match action {
            Action::Quit => {
                self.quitting = true;
                self.next_slow_check = 0.0;
            }
            Action::UpdateLater => self.model.update = Update::None,
            Action::ChooseCity => {
                let window = self.hwnd.0 as isize;
                // on its own thread, so the island keeps moving
                std::thread::spawn(move || {
                    if let Some(place) = ask::for_city() {
                        *CHOSEN.lock().unwrap() = Some(place);
                        unsafe {
                            let window = HWND(window as *mut _);
                            let _ = PostMessageW(window, WM_CITY, WPARAM(0), LPARAM(0));
                        }
                    }
                });
            }
            Action::Change(settings) => {
                settings.save();
                if settings.place != self.model.settings.place {
                    self.forecast.follow(settings.place.clone());
                }
                self.model.settings = settings;
                if !self.model.settings.clipboard {
                    self.model.forget_clips();
                }
                self.next_clock = 0.0;
            }
        }
    }

    fn check_clock(&mut self, now: f64) {
        self.next_clock = now + system::next_second();
        let settings = &self.model.settings;
        let time = system::time_text(settings.hours, settings.seconds);
        if time != self.time {
            self.time = time;
            self.date = system::date_text();
            self.model.set_today(system::today(), now);
            let (hour, minute) = system::hour_and_minute();
            self.model.daylight = hour as f32 + minute as f32 / 60.0;
            let time = system::time_text(self.model.settings.hours, false);
            // not in the middle of a film
            if self.model.strike(hour, minute, &time, now) && self.visible {
                chime::play();
            }
            self.dirty = true;
        }
    }

    fn slow_checks(&mut self, now: f64) {
        self.next_slow_check = now + 1.0;
        let battery = system::battery();
        if battery != self.model.battery {
            self.model.set_battery(battery, now);
            self.dirty = true;
        }
        self.model.set_services(&apps::open_services(), now);
        let stats = Stats {
            cpu: self.cpu.sample().unwrap_or(0.0),
            memory: system::memory_load(),
            sensors: self.model.stats.sensors,
            uptime_minutes: system::uptime_minutes(),
            charge: battery.map_or(0.0, |b| f32::from(b.percent) / 100.0),
        };
        self.model.set_stats(stats, now);
        // the installer should have closed us by now
        if self.model.update == Update::Installing && now - self.install_started > INSTALL_TIMEOUT {
            self.model.update = Update::Ready;
        }
        let covered = system::fullscreen_app_on(self.place.monitor, self.hwnd);
        let gaming = covered && self.model.settings.game_bar && apps::is_playing_a_game();
        if gaming != self.model.gaming {
            self.model.gaming = gaming;
            self.let_clicks_through(gaming);
            self.dirty = true;
        }
        let visible = (!covered || gaming) && !self.quitting;
        if visible != self.visible {
            self.visible = visible;
            self.dirty = true;
            self.shown.target = if visible { 1.0 } else { 0.0 };
            if visible {
                self.show_window(SW_SHOWNOACTIVATE);
            }
        }
    }

    fn let_clicks_through(&self, on: bool) {
        unsafe {
            let old = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let through = WS_EX_TRANSPARENT.0 as isize;
            let new = if on { old | through } else { old & !through };
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, new);
        }
    }

    fn show_window(&self, command: SHOW_WINDOW_CMD) {
        unsafe {
            let _ = ShowWindow(self.hwnd, command);
        }
    }

    fn tick(&mut self) -> Result<Option<u32>> {
        let now = system::now();
        let was_moving = self.motion.moving() || !self.shown.settled();
        let dt = frame_time((now - self.last_frame) as f32, was_moving);
        self.last_frame = now;
        if now >= self.next_clock {
            self.check_clock(now);
        }
        // another program can still have it open
        if self.clipboard_tries > 0 && self.model.settings.clipboard {
            self.clipboard_tries -= 1;
            if let Ok(text) = clipboard::read(self.hwnd) {
                self.clipboard_tries = 0;
                self.model.copied(text);
                self.dirty = true;
            }
        }
        if now >= self.next_slow_check {
            self.slow_checks(now);
        }

        let reachable = self.visible && !self.model.gaming;
        let pointer = self.pointer().filter(|_| reachable);
        let over = pointer.is_some_and(|p| self.motion.pill().contains(p));
        self.model.set_pointer(over || self.motion.dragging, now);
        self.model.tick(now);

        self.model.set_locks(system::locks(), now);
        let note = self.model.note();
        self.model.note_width = note.map(|n| self.renderer.note_width(n));
        let view = self.model.view();
        self.motion.aim(view, self.model.room());
        let looking = self.motion.is_open() || self.model.gaming;
        self.sensors.look(looking && self.visible);
        self.inbox.listen(self.model.settings.notifications);
        self.calls.listen(self.model.settings.calls);
        self.motion.follow(&self.model, now, pointer);
        self.motion.step(dt);
        let busy = self.motion.scene_moves()
            || view == View::Connected
            || self.model.update == Update::Installing;
        let sliding = !self.shown.settled();
        self.shown.step(dt);
        let moving = busy || sliding || self.motion.moving();
        let on_screen = self.visible || sliding;

        let bars =
            matches!(view, View::Media | View::Song | View::Player) && self.model.is_playing();
        if std::mem::take(&mut self.model.ring) {
            let _ = unsafe { MessageBeep(MB_ICONASTERISK) };
        }
        let timing = self.model.timer.is_running();
        let colours = self.model.settings.moving_edge;
        let live = colours
            || timing
            || moving
            || bars
            || self.model.pointer_inside()
            || self.model.waiting();
        if on_screen && (live || self.dirty) {
            self.present(pointer, now)?;
            self.motion.title_overflow = self.renderer.title_overflow();
            self.dirty = self.renderer.fading(now);
        }
        if sliding && !self.visible && self.shown.settled() {
            self.show_window(SW_HIDE);
            if self.quitting {
                unsafe { PostQuitMessage(0) };
            }
        }
        let next_clock = ((self.next_clock - now).max(0.0) * 1000.0) as u32 + 1;
        Ok(match () {
            () if !on_screen => Some(IDLE_WAIT),
            () if moving || self.dirty => None,
            () if bars || colours => Some(BARS_WAIT),
            () if timing && !self.model.pointer_inside() => Some(IDLE_WAIT),
            () if live => Some(POINTER_WAIT),
            () => Some(IDLE_WAIT.min(next_clock)),
        })
    }

    fn present(&mut self, pointer: Option<(f32, f32)>, now: f64) -> Result<()> {
        let level = self.audio.peak();
        self.renderer.draw(&self.motion.frame(
            &self.model,
            now,
            level,
            &self.time,
            &self.date,
            pointer,
        ))?;
        let (cx, cy) = self.renderer.size();
        let hidden = (1.0 - self.shown.value) * self.motion.pill().h;
        let mut at = self.place.origin;
        at.y -= (hidden * self.place.dpi as f32 / 96.0) as i32;
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (self.shown.value.clamp(0.0, 1.0) * 255.0) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                HDC::default(),
                Some(&at),
                Some(&SIZE { cx, cy }),
                self.renderer.canvas().dc(),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }
}

fn frame() -> Result<Option<u32>> {
    APP.with(|app| {
        let Ok(mut app) = app.try_borrow_mut() else {
            return Ok(Some(IDLE_WAIT));
        };
        let Some(app) = app.as_mut() else {
            return Ok(Some(IDLE_WAIT));
        };
        for event in EVENTS.take() {
            app.handle(event)?;
        }
        app.tick()
    })
}

fn with_app<T>(run: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|app| Some(run(app.try_borrow_mut().ok()?.as_mut()?)))
}

fn hold_open(held: bool) {
    with_app(|app| app.model.hold(held));
}

fn show_menu(hwnd: HWND) {
    let menu = with_app(|app| {
        let update = app.model.update == Update::Ready;
        Menu::new(&app.model.settings, update).ok()
    });
    let Some(menu) = menu.flatten() else { return };
    let action = unsafe {
        let _ = SetForegroundWindow(hwnd);
        hold_open(true);
        SetTimer(hwnd, MENU_TIMER, MENU_WAIT, None);
        let action = menu.ask(hwnd);
        let _ = KillTimer(hwnd, MENU_TIMER);
        hold_open(false);
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        action
    };
    if let Some(action) = action {
        with_app(|app| app.act(action));
    }
}

fn create_window() -> Result<HWND> {
    let class = w!("Mochipill");
    unsafe {
        let instance = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class,
            ..Default::default()
        });
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            w!("Mochipill"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            instance,
            None,
        )
    }
}

fn main() -> Result<()> {
    unsafe {
        let _single = CreateMutexW(None, false, w!("Mochipill.SingleInstance"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let app = App::new(create_window()?, Placement::on_primary_monitor()?)?;
    APP.set(Some(app));
    loop {
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            if msg.message == WM_QUIT {
                drop(APP.take());
                return Ok(());
            }
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        match frame()? {
            Some(wait) => unsafe {
                MsgWaitForMultipleObjects(None, false, wait, QS_ALLINPUT);
            },
            None => unsafe {
                let _ = DwmFlush();
            },
        }
    }
}
