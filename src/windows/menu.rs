use island::model::{Model, View};
use island::platform::media::Command;
use island::settings::Settings;

use crate::app::Action;

use windows::core::{Result, HSTRING};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, TrackPopupMenu, HMENU, MF_CHECKED,
    MF_POPUP, MF_SEPARATOR, MF_STRING, TPM_CENTERALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
};

pub struct Menu {
    actions: Vec<Action>,
    main: HMENU,
}

impl Menu {
    pub fn new(model: &Model, update: bool) -> Result<Self> {
        let settings = &model.settings;
        let main = unsafe { CreatePopupMenu()? };
        let mut menu = Self {
            actions: Vec::new(),
            main,
        };
        if update {
            menu.item(main, "Update later", false, Action::UpdateLater)?;
            menu.line(main)?;
        }
        // every page gets only what belongs to it
        match model.view() {
            View::Player => {
                menu.player(main, model.is_playing())?;
                menu.line(main)?;
            }
            View::Clipboard => {
                menu.item(main, "Clear copied texts", false, Action::ForgetClips)?;
                menu.line(main)?;
            }
            View::Clock | View::Media | View::Dashboard => {
                menu.weather(main, settings)?;
                menu.line(main)?;
            }
            _ => {}
        }
        menu.item(main, "Quit", false, Action::Quit)?;
        Ok(menu)
    }

    fn player(&mut self, to: HMENU, playing: bool) -> Result<()> {
        let label = if playing { "Pause" } else { "Play" };
        self.item(to, label, false, Action::Media(Command::PlayPause))?;
        self.item(to, "Next song", false, Action::Media(Command::Next))?;
        self.item(to, "Previous song", false, Action::Media(Command::Previous))
    }

    fn weather(&mut self, to: HMENU, settings: &Settings) -> Result<()> {
        let weather = self.group(to, "Weather")?;
        let label = match &settings.place {
            Some(place) => format!("Change city ({})...", place.name),
            None => "Choose city...".to_owned(),
        };
        self.item(weather, &label, false, Action::ChooseCity)?;
        if settings.place.is_some() {
            self.switch(weather, "Fahrenheit", settings, |s| &mut s.fahrenheit)?;
            self.switch(weather, "Rain, snow and stars", settings, |s| {
                &mut s.effects
            })?;
            self.line(weather)?;
            let mut without = settings.clone();
            without.place = None;
            self.item(weather, "Turn off", false, Action::Change(without))?;
        }
        Ok(())
    }

    fn item(&mut self, to: HMENU, label: &str, on: bool, action: Action) -> Result<()> {
        self.actions.push(action);
        let flags = if on {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        unsafe { AppendMenuW(to, flags, self.actions.len(), &HSTRING::from(label)) }
    }

    fn line(&self, to: HMENU) -> Result<()> {
        unsafe { AppendMenuW(to, MF_SEPARATOR, 0, None) }
    }

    fn group(&mut self, to: HMENU, label: &str) -> Result<HMENU> {
        let group = unsafe { CreatePopupMenu()? };
        unsafe { AppendMenuW(to, MF_POPUP, group.0 as usize, &HSTRING::from(label))? };
        Ok(group)
    }

    fn switch(
        &mut self,
        to: HMENU,
        label: &str,
        settings: &Settings,
        part: impl Fn(&mut Settings) -> &mut bool,
    ) -> Result<()> {
        let mut changed = settings.clone();
        let value = part(&mut changed);
        let was = std::mem::replace(value, !*value);
        self.item(to, label, was, Action::Change(changed))
    }

    pub fn ask(&self, hwnd: HWND) -> Option<Action> {
        let mut p = POINT::default();
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_CENTERALIGN;
        let chosen = unsafe {
            let _ = GetCursorPos(&mut p);
            TrackPopupMenu(self.main, flags, p.x, p.y, 0, hwnd, None)
        };
        let index = usize::try_from(chosen.0).ok()?.checked_sub(1)?;
        self.actions.get(index).cloned()
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        // takes its groups along
        unsafe {
            let _ = DestroyMenu(self.main);
        }
    }
}
