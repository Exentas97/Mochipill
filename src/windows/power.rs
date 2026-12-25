use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED,
    SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::{
    ExitWindowsEx, LockWorkStation, EWX_REBOOT, SHTDN_REASON_FLAG_PLANNED,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Lock,
    Sleep,
    Restart,
}

pub fn run(power: Power) -> windows::core::Result<()> {
    unsafe {
        match power {
            Power::Lock => LockWorkStation(),
            Power::Sleep => {
                allow()?;
                SetSuspendState(false, false, false).ok()
            }
            // not forced, so apps can still ask about unsaved work
            Power::Restart => {
                allow()?;
                ExitWindowsEx(EWX_REBOOT, SHTDN_REASON_FLAG_PLANNED)
            }
        }
    }
}

// windows wants this switched on before it lets a program do either
unsafe fn allow() -> windows::core::Result<()> {
    let mut token = HANDLE::default();
    let access = TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY;
    OpenProcessToken(GetCurrentProcess(), access, &mut token)?;
    let mut wanted = TOKEN_PRIVILEGES {
        PrivilegeCount: 1,
        Privileges: [LUID_AND_ATTRIBUTES {
            Attributes: SE_PRIVILEGE_ENABLED,
            ..Default::default()
        }],
    };
    let done = LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut wanted.Privileges[0].Luid)
        .and_then(|_| AdjustTokenPrivileges(token, false, Some(&wanted), 0, None, None));
    let _ = CloseHandle(token);
    done
}
