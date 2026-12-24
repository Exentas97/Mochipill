use std::path::PathBuf;

use crate::weather::Place;

pub trait Choice: Copy + PartialEq + Sized + 'static {
    // the value, its name in the file and its name in the menu
    const ALL: &'static [(Self, &'static str, &'static str)];

    fn key(self) -> &'static str {
        let found = Self::ALL.iter().find(|(value, ..)| *value == self);
        found.map_or("", |(_, key, _)| key)
    }

    fn from_key(key: &str) -> Option<Self> {
        let found = Self::ALL.iter().find(|(_, k, _)| *k == key);
        found.map(|(value, ..)| *value)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hours {
    #[default]
    Windows,
    Twelve,
    TwentyFour,
}

impl Choice for Hours {
    const ALL: &'static [(Self, &'static str, &'static str)] = &[
        (Self::Windows, "windows", "Same as Windows"),
        (Self::Twelve, "12", "12-hour"),
        (Self::TwentyFour, "24", "24-hour"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClockStyle {
    #[default]
    Bold,
    Light,
    Technical,
    Mono,
    Serif,
}

impl Choice for ClockStyle {
    const ALL: &'static [(Self, &'static str, &'static str)] = &[
        (Self::Bold, "bold", "Bold"),
        (Self::Light, "light", "Light"),
        (Self::Technical, "technical", "Technical"),
        (Self::Mono, "mono", "Mono"),
        (Self::Serif, "serif", "Serif"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Obsidian,
    Glass,
}

impl Choice for Theme {
    const ALL: &'static [(Self, &'static str, &'static str)] = &[
        (Self::Obsidian, "obsidian", "Obsidian"),
        (Self::Glass, "glass", "Glass"),
    ];
}

impl Choice for bool {
    const ALL: &'static [(Self, &'static str, &'static str)] =
        &[(true, "yes", "On"), (false, "no", "Off")];
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub hours: Hours,
    pub seconds: bool,
    pub chime: bool,
    pub clock_style: ClockStyle,
    pub theme: Theme,
    pub moving_edge: bool,
    pub seasons: bool,
    pub quote: bool,
    pub game_bar: bool,
    pub greeting: bool,
    pub notifications: bool,
    pub calls: bool,
    pub tell_locks: bool,
    pub tell_busy: bool,
    pub tell_downloads: bool,
    pub clipboard: bool,
    pub pause_when_locked: bool,
    pub place: Option<Place>,
    pub fahrenheit: bool,
    pub effects: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hours: Hours::Windows,
            seconds: false,
            chime: false,
            clock_style: ClockStyle::Bold,
            theme: Theme::Obsidian,
            moving_edge: false,
            seasons: true,
            quote: true,
            game_bar: false,
            greeting: true,
            notifications: false,
            calls: false,
            tell_locks: true,
            tell_busy: true,
            tell_downloads: true,
            clipboard: true,
            pause_when_locked: true,
            place: None,
            fahrenheit: false,
            effects: true,
        }
    }
}

fn read<T: Choice>(value: &str, into: &mut T) {
    if let Some(new) = T::from_key(value) {
        *into = new;
    }
}

impl Settings {
    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        let mut place = Place::default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let value = value.trim();
            match key.trim() {
                "hours" => read(value, &mut s.hours),
                "seconds" => read(value, &mut s.seconds),
                "hourly chime" => read(value, &mut s.chime),
                "clock style" => read(value, &mut s.clock_style),
                "theme" => read(value, &mut s.theme),
                "moving edge" => read(value, &mut s.moving_edge),
                "seasonal looks" => read(value, &mut s.seasons),
                "game bar" => read(value, &mut s.game_bar),
                "quote of the day" => read(value, &mut s.quote),
                "calls" => read(value, &mut s.calls),
                "windows notifications" => read(value, &mut s.notifications),
                "greeting" => read(value, &mut s.greeting),
                "caps lock notices" => read(value, &mut s.tell_locks),
                "busy notices" => read(value, &mut s.tell_busy),
                "download notices" => read(value, &mut s.tell_downloads),
                "clipboard history" => read(value, &mut s.clipboard),
                "pause when locked" => read(value, &mut s.pause_when_locked),
                "fahrenheit" => read(value, &mut s.fahrenheit),
                "weather effects" => read(value, &mut s.effects),
                "city" => place.name = value.to_owned(),
                "latitude" => place.latitude = value.parse().unwrap_or_default(),
                "longitude" => place.longitude = value.parse().unwrap_or_default(),
                _ => {}
            }
        }
        s.place = Some(place).filter(|p| !p.name.is_empty());
        s
    }

    fn text(&self) -> String {
        let mut text = String::new();
        let mut line = |key: &str, value: &str| text += &format!("{key} = {value}\n");
        line("hours", self.hours.key());
        line("seconds", self.seconds.key());
        line("hourly chime", self.chime.key());
        line("clock style", self.clock_style.key());
        line("theme", self.theme.key());
        line("moving edge", self.moving_edge.key());
        line("seasonal looks", self.seasons.key());
        line("game bar", self.game_bar.key());
        line("quote of the day", self.quote.key());
        line("calls", self.calls.key());
        line("windows notifications", self.notifications.key());
        line("greeting", self.greeting.key());
        line("caps lock notices", self.tell_locks.key());
        line("busy notices", self.tell_busy.key());
        line("download notices", self.tell_downloads.key());
        line("clipboard history", self.clipboard.key());
        line("pause when locked", self.pause_when_locked.key());
        line("fahrenheit", self.fahrenheit.key());
        line("weather effects", self.effects.key());
        if let Some(place) = &self.place {
            line("city", &place.name);
            line("latitude", &place.latitude.to_string());
            line("longitude", &place.longitude.to_string());
        }
        text
    }

    pub fn load() -> Self {
        let text = file().and_then(|f| std::fs::read_to_string(f).ok());
        Self::parse(&text.unwrap_or_default())
    }

    pub fn save(&self) {
        let Some(file) = file() else { return };
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::write(file, self.text());
    }
}

fn file() -> Option<PathBuf> {
    let folder = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(folder).join("Mochipill").join("settings.txt"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comes_back_the_way_it_was_saved() {
        let s = Settings {
            hours: Hours::TwentyFour,
            seconds: true,
            chime: true,
            clock_style: ClockStyle::Serif,
            theme: Theme::Glass,
            moving_edge: true,
            seasons: false,
            quote: false,
            game_bar: true,
            greeting: false,
            notifications: true,
            calls: true,
            tell_locks: false,
            tell_busy: false,
            tell_downloads: false,
            clipboard: false,
            pause_when_locked: false,
            place: Some(Place {
                name: "S\u{e3}o Paulo".to_owned(),
                latitude: -23.5475,
                longitude: -46.63611,
            }),
            fahrenheit: true,
            effects: false,
        };
        assert_eq!(Settings::parse(&s.text()), s);
        assert_eq!(Settings::parse(""), Settings::default());
    }

    #[test]
    fn ignores_what_it_does_not_know() {
        let s = Settings::parse("hours = 25\nseconds=yes\nnonsense\nother = 1");
        assert_eq!(s.hours, Hours::Windows);
        assert!(s.seconds);
    }
}
