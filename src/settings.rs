use std::path::PathBuf;

use crate::features::weather::Place;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hours {
    #[default]
    Windows,
    Twelve,
    TwentyFour,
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Obsidian,
    Glass,
}

// only the weather is up to the user, the rest is part of the design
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
    // said once that windows blocks notifications
    pub told_blocked: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hours: Hours::Twelve,
            seconds: false,
            chime: true,
            clock_style: ClockStyle::Bold,
            theme: Theme::Obsidian,
            moving_edge: false,
            seasons: true,
            quote: true,
            game_bar: true,
            greeting: true,
            notifications: true,
            calls: true,
            tell_locks: true,
            tell_busy: true,
            tell_downloads: true,
            clipboard: true,
            pause_when_locked: true,
            place: None,
            fahrenheit: false,
            effects: true,
            told_blocked: false,
        }
    }
}

fn read(value: &str, into: &mut bool) {
    match value {
        "yes" => *into = true,
        "no" => *into = false,
        _ => {}
    }
}

impl Settings {
    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        let mut place = Place::default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let value = value.trim();
            match key.trim() {
                "fahrenheit" => read(value, &mut s.fahrenheit),
                "weather effects" => read(value, &mut s.effects),
                "told about notifications" => read(value, &mut s.told_blocked),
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
        let word = |on| if on { "yes" } else { "no" };
        line("fahrenheit", word(self.fahrenheit));
        line("weather effects", word(self.effects));
        line("told about notifications", word(self.told_blocked));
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

#[cfg(windows)]
fn file() -> Option<PathBuf> {
    let folder = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(folder).join("Mochipill").join("settings.txt"))
}

#[cfg(not(windows))]
fn file() -> Option<PathBuf> {
    let home = || Some(PathBuf::from(std::env::var_os("HOME")?).join(".config"));
    let folder = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    Some(folder.or_else(home)?.join("mochipill").join("settings.txt"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comes_back_the_way_it_was_saved() {
        let s = Settings {
            place: Some(Place {
                name: "S\u{e3}o Paulo".to_owned(),
                latitude: -23.5475,
                longitude: -46.63611,
            }),
            fahrenheit: true,
            effects: false,
            told_blocked: true,
            ..Settings::default()
        };
        assert_eq!(Settings::parse(&s.text()), s);
        assert_eq!(Settings::parse(""), Settings::default());
    }

    #[test]
    fn an_old_file_cannot_change_the_design() {
        let old = "hours = 24\ntheme = glass\nhourly chime = no\nnonsense\nfahrenheit=yes";
        let s = Settings::parse(old);
        assert!(s.fahrenheit);
        let design = Settings {
            fahrenheit: true,
            ..Settings::default()
        };
        assert_eq!(s, design);
    }
}
