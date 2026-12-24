//! Notices when Spotify or YouTube is open.
//!
//! Only window titles and program names are looked at, and nothing is kept.

use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, TRUE};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
};

use crate::model::Service;

/// The services that have a window open right now.
pub fn open_services() -> Vec<Service> {
    let mut found = Vec::new();
    // Fails only if the desktop is unavailable, for example on the lock screen.
    let _ = unsafe {
        EnumWindows(
            Some(visit),
            LPARAM(&mut found as *mut Vec<Service> as isize),
        )
    };
    found
}

extern "system" fn visit(window: HWND, found: LPARAM) -> BOOL {
    // SAFETY: `open_services` passes a vector that outlives the enumeration.
    let found = unsafe { &mut *(found.0 as *mut Vec<Service>) };
    if let Some(service) = service_of(window) {
        if !found.contains(&service) {
            found.push(service);
        }
    }
    TRUE
}

fn service_of(window: HWND) -> Option<Service> {
    let mut title = [0u16; 512];
    let len = unsafe {
        if !IsWindowVisible(window).as_bool() {
            return None;
        }
        GetWindowTextW(window, &mut title).max(0) as usize
    };
    if len == 0 {
        return None;
    }
    if is_youtube(&String::from_utf16_lossy(&title[..len])) {
        return Some(Service::YouTube);
    }
    // Spotify's title is the current song, so go by the program instead.
    is_spotify(&program(window)?).then_some(Service::Spotify)
}

/// Full path of the program that owns a window.
fn program(window: HWND) -> Option<String> {
    let mut path = [0u16; 512];
    let mut len = path.len() as u32;
    unsafe {
        let mut id = 0;
        GetWindowThreadProcessId(window, Some(&mut id));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        result.ok()?;
    }
    Some(String::from_utf16_lossy(&path[..len as usize]))
}

fn is_spotify(program: &str) -> bool {
    let name = program.rsplit('\\').next().unwrap_or_default();
    name.eq_ignore_ascii_case("spotify.exe")
}

/// Whether a browser window's title says that its current tab is on YouTube,
/// for example `(3) Some video - YouTube - Google Chrome`.
fn is_youtube(title: &str) -> bool {
    const BROWSERS: [&str; 8] = [
        "Google Chrome",
        "Brave",
        "Microsoft Edge",
        "Mozilla Firefox",
        "Opera",
        "Vivaldi",
        "Zen Browser",
        "Chromium",
    ];
    // Edge puts an invisible character in its own name.
    let title = title.replace('\u{200b}', "").replace(" \u{2014} ", " - ");
    let mut parts = title.rsplit(" - ");
    if !parts.next().is_some_and(|name| BROWSERS.contains(&name)) {
        return false;
    }
    // Edge can add the profile name before its own, so look at two parts there.
    let depth = if title.ends_with("Microsoft Edge") {
        2
    } else {
        1
    };
    parts.take(depth).any(is_youtube_page)
}

/// The site name on its own, or with what browsers add around it: an unread
/// count in front, or the number of other tabs behind.
fn is_youtube_page(part: &str) -> bool {
    let part = match part.split_once(") ") {
        Some((count, rest)) if count.starts_with('(') => rest,
        _ => part,
    };
    part == "YouTube" || part.starts_with("YouTube and ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_youtube_in_browser_titles() {
        for title in [
            "YouTube - Brave",
            "(3) YouTube - Google Chrome",
            "(3) A video - with dashes - YouTube - Google Chrome",
            "A video - YouTube \u{2014} Mozilla Firefox",
            "A video - YouTube and 4 more pages - Personal - Microsoft\u{200b} Edge",
            "A video - YouTube - Microsoft\u{200b} Edge",
        ] {
            assert!(is_youtube(title), "{title}");
        }
    }

    #[test]
    fn ignores_pages_that_only_mention_youtube() {
        for title in [
            "YouTube - Google Search - Google Chrome",
            "YouTube and its history - Wikipedia - Brave",
            "YouTube Music - Brave",
            "notes about YouTube - Notepad",
            "YouTube",
            "",
        ] {
            assert!(!is_youtube(title), "{title}");
        }
    }

    #[test]
    fn recognises_spotify_by_its_program() {
        assert!(is_spotify(
            r"C:\Users\me\AppData\Roaming\Spotify\Spotify.exe"
        ));
        assert!(!is_spotify(r"C:\Spotify\SpotifyLauncher.exe"));
        assert!(!is_spotify(""));
    }

    #[test]
    fn looking_at_real_windows_works() {
        assert!(open_services().len() <= 2);
    }
}
