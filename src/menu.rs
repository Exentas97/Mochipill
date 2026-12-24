use island::settings::{Choice, Settings};

use windows::core::{Result, HSTRING};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, TrackPopupMenu, HMENU, MF_CHECKED,
    MF_POPUP, MF_SEPARATOR, MF_STRING, TPM_CENTERALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Quit,
    UpdateLater,
    ChooseCity,
    Change(Settings),
}

pub struct Menu {
    actions: Vec<Action>,
    main: HMENU,
}

impl Menu {
    pub fn new(settings: &Settings, update: bool) -> Result<Self> {
        let main = unsafe { CreatePopupMenu()? };
        let mut menu = Self {
            actions: Vec::new(),
            main,
        };
        if update {
            menu.item(main, "Update later", false, Action::UpdateLater)?;
        }
        let clock = menu.group("Clock")?;
        menu.choices(clock, settings, |s| &mut s.hours)?;
        menu.line(clock)?;
        menu.switch(clock, "Seconds", settings, |s| &mut s.seconds)?;
        menu.switch(clock, "Chime every hour", settings, |s| &mut s.chime)?;
        menu.line(clock)?;
        menu.choices(clock, settings, |s| &mut s.clock_style)?;
        let look = menu.group("Look")?;
        menu.choices(look, settings, |s| &mut s.theme)?;
        menu.line(look)?;
        menu.switch(look, "Moving colours on the edge", settings, |s| {
            &mut s.moving_edge
        })?;
        menu.switch(look, "Christmas, New Year and Eid", settings, |s| {
            &mut s.seasons
        })?;
        let notices = menu.group("Notices")?;
        menu.switch(notices, "Notifications from other apps", settings, |s| {
            &mut s.notifications
        })?;
        menu.switch(notices, "Answer calls from here", settings, |s| {
            &mut s.calls
        })?;
        menu.line(notices)?;
        menu.switch(notices, "Greeting when the PC starts", settings, |s| {
            &mut s.greeting
        })?;
        menu.switch(notices, "Caps Lock and Num Lock", settings, |s| {
            &mut s.tell_locks
        })?;
        menu.switch(notices, "High CPU or RAM use", settings, |s| {
            &mut s.tell_busy
        })?;
        menu.switch(notices, "Finished downloads", settings, |s| {
            &mut s.tell_downloads
        })?;
        let weather = menu.group("Weather")?;
        let label = match &settings.place {
            Some(place) => format!("Change city ({})...", place.name),
            None => "Choose city...".to_owned(),
        };
        menu.item(weather, &label, false, Action::ChooseCity)?;
        if settings.place.is_some() {
            menu.switch(weather, "Fahrenheit", settings, |s| &mut s.fahrenheit)?;
            menu.switch(weather, "Rain, snow and stars", settings, |s| {
                &mut s.effects
            })?;
            menu.line(weather)?;
            let mut without = settings.clone();
            without.place = None;
            menu.item(weather, "Turn off", false, Action::Change(without))?;
        }
        menu.switch(main, "Quote of the day", settings, |s| &mut s.quote)?;
        menu.switch(main, "CPU, GPU and heat in games", settings, |s| {
            &mut s.game_bar
        })?;
        menu.switch(main, "Clipboard history", settings, |s| &mut s.clipboard)?;
        menu.switch(main, "Pause music when the PC locks", settings, |s| {
            &mut s.pause_when_locked
        })?;
        menu.line(main)?;
        menu.item(main, "Quit", false, Action::Quit)?;
        Ok(menu)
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

    fn group(&self, label: &str) -> Result<HMENU> {
        unsafe {
            let group = CreatePopupMenu()?;
            AppendMenuW(self.main, MF_POPUP, group.0 as usize, &HSTRING::from(label))?;
            Ok(group)
        }
    }

    fn choices<T: Choice>(
        &mut self,
        to: HMENU,
        settings: &Settings,
        part: impl Fn(&mut Settings) -> &mut T,
    ) -> Result<()> {
        let now = *part(&mut settings.clone());
        for (value, _, label) in T::ALL {
            let mut changed = settings.clone();
            *part(&mut changed) = *value;
            self.item(to, label, *value == now, Action::Change(changed))?;
        }
        Ok(())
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
