use std::cell::RefCell;
use std::sync::Mutex;

use island::features::weather::Place;
use island::model::Update;
use island::platform::clipboard;
use island::platform::draw::Canvas;
use island::platform::system;
use island::ui::layout::{fitting, Rect, CANVAS_W};

use crate::app::{App, Event, IDLE_WAIT};
use crate::ask;
use crate::menu::Menu;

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
    SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_APP, WM_CAPTURECHANGED, WM_CLIPBOARDUPDATE,
    WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_NULL, WM_QUIT, WM_RBUTTONUP, WM_TIMER, WM_WTSSESSION_CHANGE, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    WTS_SESSION_LOCK,
};

const WM_WAKE: u32 = WM_APP + 1;
const WM_CITY: u32 = WM_APP + 8;
const MENU_TIMER: usize = 1;
const MENU_WAIT: u32 = 10;

static CHOSEN: Mutex<Option<Place>> = Mutex::new(None);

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
        WM_CITY => match CHOSEN.lock().unwrap().take() {
            Some(place) => Event::CityChosen(place),
            None => return LRESULT(0),
        },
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

pub struct Window {
    hwnd: HWND,
    place: Placement,
}

impl Window {
    fn open() -> Result<Self> {
        let hwnd = create_window()?;
        unsafe {
            let _ = AddClipboardFormatListener(hwnd);
            let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        }
        let place = Placement::on_primary_monitor()?;
        Ok(Self { hwnd, place })
    }

    // for other threads, when they have something new
    pub fn waker(&self) -> impl Fn() + Send + Clone + 'static {
        let raw = self.hwnd.0 as isize;
        move || post(raw, WM_WAKE)
    }

    pub fn find_place(&mut self) -> Result<()> {
        self.place = Placement::on_primary_monitor()?;
        Ok(())
    }

    pub fn dpi(&self) -> u32 {
        self.place.dpi
    }

    // measured like the layout, from the corner of the canvas
    pub fn pointer(&self) -> Option<(f32, f32)> {
        let mut p = POINT::default();
        unsafe { GetCursorPos(&mut p) }.ok()?;
        let scale = 96.0 / self.place.dpi as f32;
        Some((
            (p.x - self.place.origin.x) as f32 * scale,
            (p.y - self.place.origin.y) as f32 * scale,
        ))
    }

    pub fn hold_pointer(&self, on: bool) {
        unsafe {
            if on {
                SetCapture(self.hwnd);
            } else {
                let _ = ReleaseCapture();
            }
        }
    }

    pub fn copied(&self) -> Result<Option<String>> {
        clipboard::read(self.hwnd)
    }

    pub fn copy(&self, text: &str) {
        let _ = clipboard::write(self.hwnd, text);
    }

    pub fn ask_for_city(&self) {
        let raw = self.hwnd.0 as isize;
        // on its own thread, so the island keeps moving
        std::thread::spawn(move || {
            if let Some(place) = ask::for_city() {
                *CHOSEN.lock().unwrap() = Some(place);
                post(raw, WM_CITY);
            }
        });
    }

    pub fn is_covered(&self) -> bool {
        system::fullscreen_app_on(self.place.monitor, self.hwnd)
    }

    pub fn let_clicks_through(&self, on: bool) {
        unsafe {
            let old = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let through = WS_EX_TRANSPARENT.0 as isize;
            let new = if on { old | through } else { old & !through };
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, new);
        }
    }

    pub fn show(&self) {
        let _ = unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
    }

    pub fn hide(&self) {
        let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
    }

    pub fn quit(&self) {
        unsafe { PostQuitMessage(0) };
    }

    pub fn beep(&self) {
        let _ = unsafe { MessageBeep(MB_ICONASTERISK) };
    }

    // moved up by `hidden`, and as see-through as `seen` says
    pub fn present(&self, canvas: &Canvas, _pill: Rect, hidden: f32, seen: f32) -> Result<()> {
        let (left, width) = canvas.part();
        let mut at = self.place.origin;
        at.x += left;
        at.y -= (hidden * self.place.dpi as f32 / 96.0) as i32;
        let size = SIZE {
            cx: width,
            cy: canvas.height,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (seen * 255.0) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                HDC::default(),
                Some(&at),
                Some(&size),
                canvas.dc(),
                Some(&POINT { x: left, y: 0 }),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }
}

fn post(window: isize, message: u32) {
    let window = HWND(window as *mut _);
    let _ = unsafe { PostMessageW(window, message, WPARAM(0), LPARAM(0)) };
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
            let screen = info.rcMonitor;
            let dpi = fitting(dpi, screen.right - screen.left);
            let width = (CANVAS_W * dpi as f32 / 96.0).ceil() as i32;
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
        Menu::new(&app.model, update).ok()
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

pub fn run() -> Result<()> {
    unsafe {
        let _single = CreateMutexW(None, false, w!("Mochipill.SingleInstance"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let app = App::new(Window::open()?)?;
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
