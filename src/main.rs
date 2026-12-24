#![windows_subsystem = "windows"]

//! The window, its input, and the loop that ties everything together.

use std::cell::RefCell;
use std::sync::Arc;

use island::anim::{RectSpring, Spring};
use island::apps;
use island::audio::{self, AudioState};
use island::layout::{self, Control, CANVAS_W};
use island::media::{Command, MediaWatcher};
use island::model::{Model, Stats, View};
use island::render::{Frame, Renderer};
use island::system::{self, CpuMeter};

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, COLORREF, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, HDC, HMONITOR,
    MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, KillTimer, LoadCursorW, MsgWaitForMultipleObjects, PeekMessageW, PostMessageW,
    PostQuitMessage, RegisterClassW, SetForegroundWindow, SetTimer, ShowWindow, TrackPopupMenu,
    TranslateMessage, UpdateLayeredWindow, IDC_ARROW, MF_CHECKED, MF_SEPARATOR, MF_STRING, MSG,
    PM_REMOVE, QS_ALLINPUT, SW_HIDE, SW_SHOWNOACTIVATE, TPM_CENTERALIGN, TPM_NONOTIFY,
    TPM_RETURNCMD, ULW_ALPHA, WM_APP, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_NULL, WM_QUIT, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WM_WAKE: u32 = WM_APP + 1;
const MENU_STARTUP: usize = 1;
const MENU_QUIT: usize = 2;
const MENU_TIMER: usize = 1;
/// Milliseconds between frames while the menu is open.
const MENU_WAIT: u32 = 10;

/// Milliseconds between frames when nothing is changing size.
const IDLE_WAIT: u32 = 500;
const BARS_WAIT: u32 = 33;
const POINTER_WAIT: u32 = 50;

#[derive(Clone, Copy)]
enum Event {
    Refresh,
    PointerMoved,
    Click,
    DisplayChanged,
}

thread_local! {
    /// Filled by the window procedure and handled by the main loop, so app
    /// state is never touched while Windows is calling into us.
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let event = match msg {
        WM_WAKE => Event::Refresh,
        WM_MOUSEMOVE => Event::PointerMoved,
        WM_LBUTTONUP => Event::Click,
        WM_DISPLAYCHANGE | WM_DPICHANGED => Event::DisplayChanged,
        WM_RBUTTONUP => {
            show_menu(hwnd);
            return LRESULT(0);
        }
        WM_TIMER => {
            // Errors are not lost: the main loop hits them again on its next frame.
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

/// Where the window sits, in physical pixels.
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
    audio: Arc<AudioState>,
    cpu: CpuMeter,
    width: Spring,
    height: Spring,
    opacity: Spring,
    cover: RectSpring,
    bars: RectSpring,
    art_opacity: Spring,
    shown: View,
    time: String,
    date: String,
    visible: bool,
    dirty: bool,
    last_frame: f64,
    next_slow_check: f64,
}

impl App {
    fn new(hwnd: HWND, place: Placement) -> Result<Self> {
        // HWND is not Send, but posting to it from another thread is allowed.
        let raw = hwnd.0 as isize;
        let wake = move || unsafe {
            let _ = PostMessageW(HWND(raw as *mut _), WM_WAKE, WPARAM(0), LPARAM(0));
        };
        let mut model = Model::default();
        model.battery = system::battery();
        let (w, h) = layout::size(View::Clock, model.battery.is_some());
        Ok(Self {
            hwnd,
            renderer: Renderer::new(place.dpi)?,
            place,
            model,
            media: MediaWatcher::start(wake),
            audio: audio::watch(wake),
            cpu: CpuMeter::default(),
            width: Spring::fluid(w),
            height: Spring::fluid(h),
            opacity: Spring::smooth(1.0),
            cover: RectSpring::new(layout::pill(0.0, 0.0)),
            bars: RectSpring::new(layout::pill(0.0, 0.0)),
            art_opacity: Spring::smooth(0.0),
            shown: View::Clock,
            time: String::new(),
            date: String::new(),
            visible: false,
            dirty: true,
            last_frame: system::now(),
            next_slow_check: 0.0,
        })
    }

    /// Pointer position relative to the window, in device-independent pixels.
    fn pointer(&self) -> Option<(f32, f32)> {
        let mut p = POINT::default();
        unsafe { GetCursorPos(&mut p) }.ok()?;
        let scale = 96.0 / self.place.dpi as f32;
        Some((
            (p.x - self.place.origin.x) as f32 * scale,
            (p.y - self.place.origin.y) as f32 * scale,
        ))
    }

    fn pill(&self) -> layout::Rect {
        layout::pill(self.width.value, self.height.value)
    }

    fn handle(&mut self, event: Event) -> Result<()> {
        self.dirty = true;
        let now = system::now();
        match event {
            Event::Refresh => {
                self.model.media = self.media.current();
                self.model.set_volume(self.audio.volume(), now);
            }
            Event::PointerMoved => {} // `tick` reads the position
            Event::Click => self.click(now),
            Event::DisplayChanged => {
                self.place = Placement::on_primary_monitor()?;
                self.renderer = Renderer::new(self.place.dpi)?;
            }
        }
        Ok(())
    }

    fn click(&mut self, now: f64) {
        let Some(point) = self.pointer() else { return };
        // The glow around the island also receives clicks.
        if !self.pill().contains(point) {
            return;
        }
        if self.model.view() != View::Player {
            self.model.expand();
            return;
        }
        let Some(media) = self.model.media.as_mut() else {
            return;
        };
        let command = match layout::hit(layout::target(View::Player, false), point) {
            Some(Control::Previous) => Command::Previous,
            Some(Control::Next) => Command::Next,
            Some(Control::PlayPause) => {
                // Show the change at once; the next refresh confirms it.
                media.position = media.position_at(now);
                media.sampled_at = now;
                media.playing = !media.playing;
                Command::PlayPause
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

    /// Things that change rarely: clock, battery, stats, full-screen apps.
    fn slow_checks(&mut self, now: f64) {
        self.next_slow_check = now + 1.0;
        let time = system::time_text();
        if time != self.time {
            self.time = time;
            self.date = system::date_text();
            self.dirty = true;
        }
        let battery = system::battery();
        if battery != self.model.battery {
            self.model.set_battery(battery, now);
            self.dirty = true;
        }
        self.model.set_services(&apps::open_services(), now);
        // Sampled continuously so the number is ready when the island opens.
        self.model.stats = Stats {
            cpu: self.cpu.sample().unwrap_or(0.0),
            memory: system::memory_load(),
        };
        let visible = !system::fullscreen_app_on(self.place.monitor, self.hwnd);
        if visible != self.visible {
            self.visible = visible;
            self.dirty = true;
            let command = if visible { SW_SHOWNOACTIVATE } else { SW_HIDE };
            unsafe {
                let _ = ShowWindow(self.hwnd, command);
            }
        }
    }

    /// Updates and draws one frame. Returns how long to wait before the next
    /// one, or `None` to continue on the next screen refresh.
    fn tick(&mut self) -> Result<Option<u32>> {
        let now = system::now();
        let dt = (now - self.last_frame) as f32;
        self.last_frame = now;
        if now >= self.next_slow_check {
            self.slow_checks(now);
        }

        let pointer = self.pointer().filter(|_| self.visible);
        let inside = pointer.is_some_and(|p| self.pill().contains(p));
        self.model.set_pointer(inside, now);
        self.model.tick(now);

        let view = self.model.view();
        if view != self.shown {
            self.shown = view;
            self.opacity.value = 0.0;
            self.place_artwork(view);
        }
        let (w, h) = layout::size(view, self.model.battery.is_some());
        (self.width.target, self.height.target) = (w, h);
        let mut moving = view == View::Connected || !self.cover.settled() || !self.bars.settled();
        self.cover.step(dt);
        self.bars.step(dt);
        let springs = [
            &mut self.width,
            &mut self.height,
            &mut self.opacity,
            &mut self.art_opacity,
        ];
        for spring in springs {
            moving |= !spring.settled();
            spring.step(dt);
        }

        let bars = matches!(view, View::Media | View::Player) && self.model.is_playing();
        let live = moving || bars || self.model.pointer_inside() || self.model.waiting();
        if self.visible && (live || self.dirty) {
            self.present(pointer, now)?;
            // Keep drawing until a change of cover has finished.
            self.dirty = self.renderer.fading(now);
        }
        Ok(match () {
            () if !self.visible => Some(IDLE_WAIT),
            () if moving || self.dirty => None,
            () if bars => Some(BARS_WAIT),
            () if live => Some(POINTER_WAIT),
            () => Some(IDLE_WAIT),
        })
    }

    /// Moves the cover and sound bars to their place in `view`. They glide from
    /// one view to the next, and only fade if the other view does not show them.
    fn place_artwork(&mut self, view: View) {
        let (Some(cover), Some(bars)) = (layout::cover(view), layout::bars(view)) else {
            self.art_opacity.target = 0.0;
            return;
        };
        if self.art_opacity.target == 0.0 {
            self.cover = RectSpring::new(cover);
            self.bars = RectSpring::new(bars);
            self.art_opacity.target = 1.0;
        }
        self.cover.aim(cover);
        self.bars.aim(bars);
    }

    fn present(&mut self, pointer: Option<(f32, f32)>, now: f64) -> Result<()> {
        self.renderer.draw(&Frame {
            model: &self.model,
            view: self.shown,
            width: self.width.value,
            height: self.height.value,
            opacity: self.opacity.value,
            cover: self.cover.rect(),
            bars: self.bars.rect(),
            art_opacity: self.art_opacity.value,
            now,
            level: self.audio.peak(),
            time: &self.time,
            date: &self.date,
            pointer,
        })?;
        let (cx, cy) = self.renderer.size();
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                HDC::default(),
                Some(&self.place.origin),
                Some(&SIZE { cx, cy }),
                self.renderer.dc(),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }
}

/// Handles waiting input and draws. Returns how long to wait before the next
/// frame, or `None` to continue on the next screen refresh.
fn frame() -> Result<Option<u32>> {
    APP.with(|app| {
        // Already borrowed if Windows called back into us during a frame.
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

fn hold_open(held: bool) {
    APP.with(|app| {
        if let Ok(mut app) = app.try_borrow_mut() {
            if let Some(app) = app.as_mut() {
                app.model.hold(held);
            }
        }
    });
}

/// Shows the right-click menu and waits for a choice.
///
/// Windows runs its own message loop until the menu closes, so the main loop is
/// paused. A timer draws the frames meanwhile, which needs `APP` to be free.
fn show_menu(hwnd: HWND) {
    let startup = system::starts_with_windows();
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let check = if startup { MF_CHECKED } else { MF_STRING };
        let _ = AppendMenuW(
            menu,
            MF_STRING | check,
            MENU_STARTUP,
            w!("Start with Windows"),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, w!("Quit"));
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        // Without this the menu would stay open after clicking elsewhere.
        let _ = SetForegroundWindow(hwnd);
        hold_open(true);
        SetTimer(hwnd, MENU_TIMER, MENU_WAIT, None);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_CENTERALIGN;
        let chosen = TrackPopupMenu(menu, flags, p.x, p.y, 0, hwnd, None);
        let _ = KillTimer(hwnd, MENU_TIMER);
        hold_open(false);
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        chosen.0 as usize
    };
    match chosen {
        MENU_STARTUP => {
            let _ = system::set_starts_with_windows(!startup);
        }
        MENU_QUIT => unsafe { PostQuitMessage(0) },
        _ => {}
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
        // Held until the process ends, so a second copy exits straight away.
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
