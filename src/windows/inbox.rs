use std::collections::HashSet;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use windows::core::{Interface, Result};
use windows::Foundation::Size;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus as Access,
};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};

use crate::model::Message;
use crate::platform::media::load_art;

// windows only tells packaged apps by itself, so this has to ask
const EVERY: Duration = Duration::from_millis(1200);

// where windows lets people allow it
pub const PRIVACY: &str = "ms-settings:privacy-notifications";

// the notifications other apps send, read only while it is turned on
pub struct Inbox {
    messages: Receiver<Message>,
    turned: Sender<bool>,
    on: bool,
}

impl Inbox {
    pub fn start(wake: impl Fn() + Send + 'static) -> Self {
        let (sender, messages) = channel();
        let (turned, changes) = channel();
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            while let Ok(mut on) = changes.recv() {
                let mut known = None;
                let mut complained = false;
                while on {
                    let mut new = Vec::new();
                    if is_allowed().unwrap_or(false) {
                        new = check(&mut known).unwrap_or_default();
                    } else if !complained {
                        complained = true;
                        new.push(blocked());
                    }
                    for message in new {
                        if sender.send(message).is_err() {
                            return;
                        }
                        wake();
                    }
                    match changes.recv_timeout(EVERY) {
                        Ok(changed) => on = changed,
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            }
        });
        Self {
            messages,
            turned,
            on: false,
        }
    }

    pub fn listen(&mut self, on: bool) {
        if on != self.on {
            self.on = on;
            let _ = self.turned.send(on);
        }
    }

    pub fn newest(&self) -> Option<Message> {
        self.messages.try_iter().last()
    }
}

fn is_allowed() -> Result<bool> {
    let listener = UserNotificationListener::Current()?;
    Ok(match listener.GetAccessStatus()? {
        Access::Unspecified => listener.RequestAccessAsync()?.get()?,
        known => known,
    } == Access::Allowed)
}

// leads to the switch, turning it on is up to them
fn blocked() -> Message {
    Message {
        app: PRIVACY.to_owned(),
        title: "Windows blocks notifications".to_owned(),
        text: "Click to allow them in Settings".to_owned(),
        logo: None,
    }
}

fn check(known: &mut Option<HashSet<u32>>) -> Result<Vec<Message>> {
    let listener = UserNotificationListener::Current()?;
    let all: Vec<_> = listener
        .GetNotificationsAsync(NotificationKinds::Toast)?
        .get()?
        .into_iter()
        .collect();
    let ids: Vec<_> = all.iter().map(|n| n.Id().unwrap_or(0)).collect();
    let new = unseen(known, &ids);
    let new = all.iter().zip(&ids).filter(|(_, id)| new.contains(id));
    Ok(new.filter_map(|(n, _)| read(n).ok()).collect())
}

// what was there before we looked is old news
fn unseen(known: &mut Option<HashSet<u32>>, ids: &[u32]) -> Vec<u32> {
    let old = known.replace(ids.iter().copied().collect());
    let Some(old) = old else { return Vec::new() };
    ids.iter().copied().filter(|id| !old.contains(id)).collect()
}

fn read(notification: &UserNotification) -> Result<Message> {
    let binding = notification
        .Notification()?
        .Visual()?
        .GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
    let texts = binding.GetTextElements()?.into_iter();
    let texts = texts.filter_map(|t| Some(t.Text().ok()?.to_string()));
    let info = notification.AppInfo().ok();
    let shown = info.as_ref().and_then(|info| info.DisplayInfo().ok());
    let name = shown.as_ref().and_then(|s| s.DisplayName().ok());
    let logo = shown.as_ref().and_then(|s| {
        let logo = s
            .GetLogo(Size {
                Width: 48.0,
                Height: 48.0,
            })
            .ok()?;
        load_art(&logo.cast().ok()?).ok()
    });
    let app = info.and_then(|info| info.AppUserModelId().ok());
    let name = name.unwrap_or_default().to_string();
    let (title, text) = lines(texts, &name);
    Ok(Message {
        app: app.unwrap_or_default().to_string(),
        title,
        text,
        logo,
    })
}

fn lines(texts: impl Iterator<Item = String>, app: &str) -> (String, String) {
    let tidy = |text: String| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut texts = texts.map(tidy).filter(|text| !text.is_empty());
    let title = texts.next().unwrap_or_else(|| app.to_owned());
    let rest: Vec<_> = texts.collect();
    if rest.is_empty() && title != app {
        return (app.to_owned(), title);
    }
    (title, rest.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_new_ones_are_told() {
        let mut known = None;
        assert!(unseen(&mut known, &[1, 2]).is_empty(), "already there");
        assert_eq!(unseen(&mut known, &[1, 2, 3]), [3]);
        assert!(unseen(&mut known, &[3]).is_empty());
        assert_eq!(unseen(&mut known, &[3, 4, 5]), [4, 5]);
    }

    #[test]
    fn lines_are_tidied() {
        let texts = |all: &[&str]| lines(all.iter().map(|t| t.to_string()), "Chat");
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(
            texts(&["Sam", "see you\n at 8"]),
            pair("Sam", "see you at 8")
        );
        assert_eq!(texts(&["Update ready"]), pair("Chat", "Update ready"));
        assert_eq!(texts(&["", "Sam", "one", "two"]), pair("Sam", "one two"));
        assert_eq!(texts(&[]), pair("Chat", ""));
    }
}
