use std::path::PathBuf;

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

impl Choice for bool {
    const ALL: &'static [(Self, &'static str, &'static str)] =
        &[(true, "yes", "On"), (false, "no", "Off")];
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub hours: Hours,
    pub seconds: bool,
    pub clock_style: ClockStyle,
    pub tell_locks: bool,
    pub tell_busy: bool,
    pub tell_downloads: bool,
    pub clipboard: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hours: Hours::Windows,
            seconds: false,
            clock_style: ClockStyle::Bold,
            tell_locks: true,
            tell_busy: true,
            tell_downloads: true,
            clipboard: true,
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
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let value = value.trim();
            match key.trim() {
                "hours" => read(value, &mut s.hours),
                "seconds" => read(value, &mut s.seconds),
                "clock style" => read(value, &mut s.clock_style),
                "caps lock notices" => read(value, &mut s.tell_locks),
                "busy notices" => read(value, &mut s.tell_busy),
                "download notices" => read(value, &mut s.tell_downloads),
                "clipboard history" => read(value, &mut s.clipboard),
                _ => {}
            }
        }
        s
    }

    fn text(&self) -> String {
        let mut text = String::new();
        let mut line = |key: &str, value: &str| text += &format!("{key} = {value}\n");
        line("hours", self.hours.key());
        line("seconds", self.seconds.key());
        line("clock style", self.clock_style.key());
        line("caps lock notices", self.tell_locks.key());
        line("busy notices", self.tell_busy.key());
        line("download notices", self.tell_downloads.key());
        line("clipboard history", self.clipboard.key());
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
            clock_style: ClockStyle::Serif,
            tell_locks: false,
            tell_busy: false,
            tell_downloads: false,
            clipboard: false,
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
