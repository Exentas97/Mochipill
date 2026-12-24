use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, TRUE};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOWNORMAL,
};

use crate::model::{Open, Service};

pub fn open_services() -> Vec<Open> {
    let mut found = Vec::new();
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut found as *mut Vec<Open> as isize)) };
    found
}

extern "system" fn visit(window: HWND, found: LPARAM) -> BOOL {
    let found = unsafe { &mut *(found.0 as *mut Vec<Open>) };
    if let Some(open) = service_of(window) {
        match found.iter_mut().find(|o| o.service == open.service) {
            Some(known) => known.home |= open.home,
            None => found.push(open),
        }
    }
    TRUE
}

fn service_of(window: HWND) -> Option<Open> {
    let title = title(window)?;
    let open = |service, home| Some(Open { service, home });
    if let Some(home) = site(&title, "YouTube") {
        return open(Service::YouTube, home);
    }
    if let Some(home) = site(&title, "Netflix") {
        return open(Service::Netflix, home);
    }
    open(service_with(&program(window)?, &title)?, true)
}

// films and slides are full screen too, but nobody wants numbers on them
pub fn is_playing_a_game() -> bool {
    let window = unsafe { GetForegroundWindow() };
    program(window).is_some_and(|program| !shows_films(&program))
}

fn shows_films(program: &str) -> bool {
    const OTHERS: [&str; 20] = [
        "chrome",
        "msedge",
        "firefox",
        "brave",
        "opera",
        "vivaldi",
        "zen",
        "chromium",
        "vlc",
        "mpv",
        "mpc-hc64",
        "mpc-be64",
        "potplayermini64",
        "microsoft.media.player",
        "wmplayer",
        "applicationframehost",
        "spotify",
        "powerpnt",
        "obs64",
        "explorer",
    ];
    let name = program.rsplit('\\').next().unwrap_or_default();
    let name = name.to_lowercase();
    OTHERS.contains(&name.trim_end_matches(".exe"))
}

fn title(window: HWND) -> Option<String> {
    let mut title = [0u16; 512];
    let len = unsafe {
        if !IsWindowVisible(window).as_bool() {
            return None;
        }
        GetWindowTextW(window, &mut title).max(0) as usize
    };
    (len > 0).then(|| String::from_utf16_lossy(&title[..len]))
}

// brings the player to the front, or starts it if it has no window
pub fn show(app: &str, song: &str) {
    if app.starts_with("ms-settings:") {
        return open(&HSTRING::from(app));
    }
    let mut windows: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&mut windows as *mut _ as isize)) };
    let fits = |window: &HWND| {
        let ours = program(*window).is_some_and(|p| belongs(&p, app));
        let named = !song.is_empty() && title(*window).is_some_and(|t| t.contains(song));
        u8::from(ours) * 2 + u8::from(named) * 3
    };
    // the first of equals is the one on top
    let best = windows.iter().rev().max_by_key(|w| fits(w));
    unsafe {
        if let Some(&window) = best.filter(|w| fits(w) > 0) {
            if IsIconic(window).as_bool() {
                let _ = ShowWindow(window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(window);
            return;
        }
    }
    open(&HSTRING::from(format!("shell:AppsFolder\\{app}")));
}

fn open(place: &HSTRING) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let none = PCWSTR::null();
        ShellExecuteW(None, w!("open"), place, none, none, SW_SHOWNORMAL);
    }
}

extern "system" fn collect(window: HWND, found: LPARAM) -> BOOL {
    let found = unsafe { &mut *(found.0 as *mut Vec<HWND>) };
    if title(window).is_some() {
        found.push(window);
    }
    TRUE
}

// "Spotify.exe", "Chrome" or "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"
fn belongs(program: &str, app: &str) -> bool {
    let name = |s: &str| {
        let s = s.rsplit(['\\', '!']).next().unwrap_or_default();
        s.to_lowercase().trim_end_matches(".exe").to_owned()
    };
    !app.is_empty() && name(program) == name(app)
}

pub fn program(window: HWND) -> Option<String> {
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

fn service_with(program: &str, title: &str) -> Option<Service> {
    let name = program.rsplit('\\').next().unwrap_or_default();
    match name.to_lowercase().as_str() {
        // its title is the name of the song
        "spotify.exe" => Some(Service::Spotify),
        "discord.exe" | "discordptb.exe" | "discordcanary.exe" => Some(Service::Discord),
        // games and small windows of steam have other titles
        "steam.exe" | "steamwebhelper.exe" if title == "Steam" => Some(Service::Steam),
        // windows runs store apps in here
        "applicationframehost.exe" if title == "Netflix" => Some(Service::Netflix),
        _ => None,
    }
}

// some(true) on the start page of a site, some(false) deeper in it
fn site(title: &str, name: &str) -> Option<bool> {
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
    // edge hides a zero width space in its own name
    let title = title.replace('\u{200b}', "").replace(" \u{2014} ", " - ");
    let mut parts = title.rsplit(" - ");
    if !parts.next().is_some_and(|name| BROWSERS.contains(&name)) {
        return None;
    }
    let depth = if title.ends_with("Microsoft Edge") {
        2
    } else {
        1
    };
    let found = parts
        .by_ref()
        .take(depth)
        .any(|part| is_page_of(part, name));
    found.then(|| parts.next().is_none())
}

fn is_page_of(part: &str, name: &str) -> bool {
    let part = match part.split_once(") ") {
        Some((count, rest)) if count.starts_with('(') => rest,
        _ => part,
    };
    let rest = part.strip_prefix(name);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(" and "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn youtube(title: &str) -> Option<bool> {
        site(title, "YouTube")
    }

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
            assert!(youtube(title).is_some(), "{title}");
        }
    }

    #[test]
    fn tells_the_start_page_from_a_video() {
        assert_eq!(youtube("YouTube - Brave"), Some(true));
        assert_eq!(youtube("(3) YouTube - Google Chrome"), Some(true));
        assert_eq!(youtube("A video - YouTube - Brave"), Some(false));
        let edge = "YouTube and 4 more pages - Personal - Microsoft\u{200b} Edge";
        assert_eq!(youtube(edge), Some(true));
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
            assert_eq!(youtube(title), None, "{title}");
        }
    }

    #[test]
    fn recognises_apps_by_their_program() {
        let spotify = r"C:\Users\me\AppData\Roaming\Spotify\Spotify.exe";
        assert_eq!(service_with(spotify, "A song"), Some(Service::Spotify));
        assert_eq!(service_with(r"C:\Spotify\SpotifyLauncher.exe", ""), None);
        assert_eq!(service_with("", ""), None);
        let discord = r"C:\Users\me\AppData\Local\Discord\app-1.0\Discord.exe";
        let title = "#general | My server - Discord";
        assert_eq!(service_with(discord, title), Some(Service::Discord));
        let steam = r"C:\Steam\bin\cef\steamwebhelper.exe";
        assert_eq!(service_with(steam, "Steam"), Some(Service::Steam));
        assert_eq!(service_with(steam, "Friends List"), None);
        assert_eq!(service_with(r"C:\Windows\explorer.exe", "Steam"), None);
    }

    #[test]
    fn recognises_netflix_in_a_browser() {
        assert_eq!(site("Netflix - Brave", "Netflix"), Some(true));
        let home = "Home - Netflix - Google Chrome";
        assert_eq!(site(home, "Netflix"), Some(false));
        let search = "netflix - Google Search - Google Chrome";
        assert_eq!(site(search, "Netflix"), None);
    }

    #[test]
    fn looking_at_real_windows_works() {
        assert!(open_services().len() <= Service::ALL.len());
    }

    #[test]
    fn finds_the_program_behind_a_song() {
        let spotify = r"C:\Users\me\AppData\Roaming\Spotify\Spotify.exe";
        assert!(belongs(spotify, "Spotify.exe"));
        assert!(belongs(
            spotify,
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"
        ));
        assert!(belongs(r"C:\Chrome\chrome.exe", "Chrome"));
        assert!(!belongs(spotify, "Chrome"));
        assert!(!belongs(spotify, ""));
    }

    #[test]
    fn films_are_not_games() {
        assert!(shows_films(r"C:\Program Files\VideoLAN\VLC\vlc.exe"));
        assert!(shows_films(r"C:\Program Files\Google\Chrome\chrome.exe"));
        assert!(!shows_films(r"D:\Games\Portal 2\portal2.exe"));
    }
}
