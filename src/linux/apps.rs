use std::cell::RefCell;
use std::process::{Command, Stdio};

use crate::features::sites::site;
use crate::model::{Open, Service};
use crate::platform::media;
use crate::platform::x::{Seen, X};

thread_local! {
    static OPEN: RefCell<Option<X>> = const { RefCell::new(None) };
}

fn with<T>(run: impl FnOnce(&X) -> crate::platform::draw::Result<T>) -> Option<T> {
    OPEN.with_borrow_mut(|x| {
        if x.is_none() {
            *x = X::connect().ok();
        }
        run(x.as_ref()?).map_err(|_| *x = None).ok()
    })
}

pub fn open_services() -> Vec<Open> {
    let mut found: Vec<Open> = Vec::new();
    let windows = with(X::windows).unwrap_or_default();
    let mut add = |open: Open| match found.iter_mut().find(|o| o.service == open.service) {
        Some(known) => known.home |= open.home,
        None => found.push(open),
    };
    windows.iter().filter_map(service_of).for_each(&mut add);
    // browsers on wayland hide their windows, but not what they play
    if let Some(service) = media::site() {
        add(Open {
            service,
            home: false,
        });
    }
    found
}

fn service_of(seen: &Seen) -> Option<Open> {
    let open = |service, home| Some(Open { service, home });
    if let Some(home) = site(&seen.title, "YouTube") {
        return open(Service::YouTube, home);
    }
    if let Some(home) = site(&seen.title, "Netflix") {
        return open(Service::Netflix, home);
    }
    open(service_with(&seen.class, &seen.title)?, true)
}

fn service_with(class: &str, title: &str) -> Option<Service> {
    match first_name(class).as_str() {
        "spotify" => Some(Service::Spotify),
        "discord" | "discordptb" | "discordcanary" => Some(Service::Discord),
        // games and small windows of steam have other titles
        "steam" | "steamwebhelper" if title == "Steam" => Some(Service::Steam),
        _ => None,
    }
}

fn first_name(class: &str) -> String {
    class.split('\0').next().unwrap_or("").to_lowercase()
}

// films, slides and terminals are full screen too, but nobody wants numbers on them
pub fn is_playing_a_game() -> bool {
    let class = with(|x| {
        let window = x.active().ok_or("nothing is in front")?;
        let class = x.property(window, x.atoms.WM_CLASS)?;
        Ok(String::from_utf8_lossy(&class.value).into_owned())
    });
    class.is_some_and(|class| !class.is_empty() && !is_no_game(&class))
}

fn is_no_game(class: &str) -> bool {
    const OTHERS: &[&str] = &[
        "firefox",
        "google-chrome",
        "chromium",
        "brave",
        "microsoft-edge",
        "opera",
        "vivaldi",
        "zen",
        "org.mozilla",
        "navigator",
        "vlc",
        "mpv",
        "totem",
        "org.gnome",
        "io.github.celluloid",
        "celluloid",
        "spotify",
        "obs",
        "libreoffice",
        "soffice",
        "gnome-terminal",
        "org.kde",
        "konsole",
        "xterm",
        "uxterm",
        "kitty",
        "alacritty",
        "org.wezfurlong",
        "com.mitchellh.ghostty",
        "terminator",
        "tilix",
        "xfce4-terminal",
        "code",
        "codium",
        "jetbrains",
        "sublime_text",
        "emacs",
        "gvim",
        "eog",
        "evince",
        "okular",
        "gwenview",
        "virt-manager",
        "virtualbox",
        "org.remmina",
    ];
    let name = first_name(class);
    OTHERS.iter().any(|other| name.starts_with(other))
}

// brings the app to the front, or starts it if it has no window
pub fn show(app: &str, song: &str) {
    let name = app.to_lowercase();
    let shown = with(|x| {
        let windows = x.windows()?;
        let fits = |seen: &Seen| {
            let class = seen.class.to_lowercase();
            let ours = !name.is_empty() && class.split('\0').any(|class| class == name);
            let named = !song.is_empty() && seen.title.contains(song);
            u8::from(ours) * 2 + u8::from(named) * 3
        };
        // the last of equals is the one on top
        let best = windows.iter().max_by_key(|seen| fits(seen));
        let best = best.filter(|seen| fits(seen) > 0).ok_or("no window")?;
        x.bring_forward(best.window)
    });
    if shown.is_some() || app.is_empty() || media::raise(app) {
        return;
    }
    let _ = Command::new("gtk-launch")
        .arg(app)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_apps_by_their_class() {
        let spotify = "spotify\0Spotify\0";
        assert_eq!(service_with(spotify, "A song"), Some(Service::Spotify));
        let discord = "discord\0discord\0";
        assert_eq!(service_with(discord, "Friends"), Some(Service::Discord));
        let steam = "steamwebhelper\0steam\0";
        assert_eq!(service_with(steam, "Steam"), Some(Service::Steam));
        assert_eq!(service_with(steam, "Friends List"), None);
        assert_eq!(service_with("gedit\0Gedit\0", "Spotify"), None);
    }

    #[test]
    fn films_and_terminals_are_no_games() {
        assert!(is_no_game("vlc\0vlc\0"));
        assert!(is_no_game("Navigator\0firefox_firefox\0"));
        assert!(is_no_game("xterm\0XTerm\0"));
        assert!(is_no_game("code\0Code\0"));
        assert!(!is_no_game("steam_app_570\0steam_app_570\0"));
    }
}
