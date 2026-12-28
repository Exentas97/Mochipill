use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HANDLE, NO_ERROR, WAIT_EVENT, WAIT_TIMEOUT};
use windows::Win32::System::Services::{
    RegisterServiceCtrlHandlerExW, SetServiceStatus, StartServiceCtrlDispatcherW,
    SERVICE_ACCEPT_SHUTDOWN, SERVICE_ACCEPT_STOP, SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP,
    SERVICE_RUNNING, SERVICE_STATUS, SERVICE_STATUS_CURRENT_STATE, SERVICE_STOPPED,
    SERVICE_TABLE_ENTRYW, SERVICE_WIN32_OWN_PROCESS,
};
use windows::Win32::System::Threading::{
    CreateEventW, SetEvent, WaitForMultipleObjects, WaitForSingleObject, INFINITE,
};

use super::share::Desk;
use super::{own_folder, Sensors};

const NAME: PCWSTR = w!("MochipillHeat");
// however often somebody asks
const REST_MS: u32 = 900;
const FAILED: u32 = 1;

static STOP: AtomicUsize = AtomicUsize::new(0);

// does nothing unless windows starts it as a service
pub fn run() {
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: PWSTR(NAME.0.cast_mut()),
            lpServiceProc: Some(main),
        },
        SERVICE_TABLE_ENTRYW::default(),
    ];
    let _ = unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) };
}

unsafe extern "system" fn main(_: u32, _: *mut PWSTR) {
    let Ok(status) = RegisterServiceCtrlHandlerExW(NAME, Some(told), None) else {
        return;
    };
    let say = |state: SERVICE_STATUS_CURRENT_STATE, code: u32| {
        let _ = SetServiceStatus(
            status,
            &SERVICE_STATUS {
                dwServiceType: SERVICE_WIN32_OWN_PROCESS,
                dwCurrentState: state,
                dwControlsAccepted: SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN,
                dwWin32ExitCode: code,
                ..Default::default()
            },
        );
    };
    let (Ok(stop), Some(desk)) = (CreateEventW(None, true, false, None), Desk::open()) else {
        say(SERVICE_STOPPED, FAILED);
        return;
    };
    STOP.store(stop.0 as usize, Ordering::SeqCst);
    say(SERVICE_RUNNING, NO_ERROR.0);
    let mut sensors = Sensors::new(own_folder());
    const ASKED: WAIT_EVENT = WAIT_EVENT(1);
    while WaitForMultipleObjects(&[stop, desk.asked], false, INFINITE) == ASKED {
        let heat = sensors.read();
        desk.put(heat, sensors.chip());
        if WaitForSingleObject(stop, REST_MS) != WAIT_TIMEOUT {
            break;
        }
    }
    say(SERVICE_STOPPED, NO_ERROR.0);
}

unsafe extern "system" fn told(what: u32, _: u32, _: *mut c_void, _: *mut c_void) -> u32 {
    if what == SERVICE_CONTROL_STOP || what == SERVICE_CONTROL_SHUTDOWN {
        let _ = SetEvent(HANDLE(STOP.load(Ordering::SeqCst) as *mut c_void));
    }
    NO_ERROR.0
}
