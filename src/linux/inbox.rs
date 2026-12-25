use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use zbus::blocking::MessageIterator;
use zbus::zvariant::OwnedValue;

use crate::model::Message;
use crate::platform::draw::Result;
use crate::platform::media::{bus, load_art};
use crate::platform::system::now;

// only windows can block them
pub const PRIVACY: &str = "nothing to allow";

const TRY_AGAIN: Duration = Duration::from_secs(10);
// gnome passes them on once more
const SAME: f64 = 2.0;
const WANTED: [&str; 2] = [
    "type='method_call',interface='org.freedesktop.Notifications',member='Notify'",
    "type='method_call',interface='org.gtk.Notifications',member='AddNotification'",
];

type Facts = HashMap<String, OwnedValue>;

// the notifications other apps send, passed on only while it is turned on
pub struct Inbox {
    messages: Receiver<Message>,
    on: Arc<AtomicBool>,
}

impl Inbox {
    pub fn start(wake: impl Fn() + Send + 'static) -> Self {
        let (sender, messages) = channel();
        let on = Arc::new(AtomicBool::new(false));
        let listening = on.clone();
        std::thread::spawn(move || loop {
            let _ = overhear(|message| {
                if listening.load(Ordering::Relaxed) {
                    let _ = sender.send(message);
                    wake();
                }
            });
            std::thread::sleep(TRY_AGAIN);
        });
        Self { messages, on }
    }

    pub fn listen(&mut self, on: bool) {
        self.on.store(on, Ordering::Relaxed);
    }

    pub fn newest(&self) -> Option<Message> {
        self.messages.try_iter().last()
    }
}

// until the connection breaks
fn overhear(mut tell: impl FnMut(Message)) -> Result<()> {
    let bus = bus()?;
    let messages = MessageIterator::from(&bus);
    let dbus = Some("org.freedesktop.DBus");
    let monitoring = Some("org.freedesktop.DBus.Monitoring");
    let rules = (WANTED.to_vec(), 0u32);
    bus.call_method(
        dbus,
        "/org/freedesktop/DBus",
        monitoring,
        "BecomeMonitor",
        &rules,
    )?;
    let mut last = (String::new(), String::new(), -SAME);
    for sent in messages {
        let sent = sent?;
        let header = sent.header();
        let member = header.member().map(|m| m.as_str());
        let read = match member {
            Some("Notify") => sent.body().deserialize().ok().and_then(notify),
            Some("AddNotification") => sent.body().deserialize().ok().and_then(add),
            _ => None,
        };
        let Some(message) = read else { continue };
        let again = last.0 == message.title && last.1 == message.text && now() - last.2 < SAME;
        if !again {
            last = (message.title.clone(), message.text.clone(), now());
            tell(message);
        }
    }
    Ok(())
}

// app, the one it replaces, icon, title, text, buttons, more facts, how long
type Notify = (String, u32, String, String, String, Vec<String>, Facts, i32);

fn notify((app, _, icon, title, text, _, facts, _): Notify) -> Option<Message> {
    let words = |key: &str| facts.get(key)?.downcast_ref::<&str>().ok();
    // 0 is for things nobody has to know
    if facts
        .get("urgency")
        .and_then(|u| u.downcast_ref::<u8>().ok())
        == Some(0)
    {
        return None;
    }
    // the island shows songs already
    if app == "Spotify" || words("category") == Some("x-gnome.music") {
        return None;
    }
    let picture = words("image-path").unwrap_or(&icon);
    message(
        words("desktop-entry").unwrap_or(&app).to_owned(),
        &title,
        &plain(&text),
        &app,
        picture,
    )
}

// app, its own name for it, and the facts
fn add((app, _, facts): (String, String, Facts)) -> Option<Message> {
    let words = |key: &str| facts.get(key)?.downcast_ref::<&str>().ok();
    let (title, text) = (words("title")?, words("body").unwrap_or_default());
    message(app.clone(), title, text, &app, "")
}

fn message(app: String, title: &str, text: &str, name: &str, picture: &str) -> Option<Message> {
    let tidy = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let (title, text) = (tidy(title), tidy(text));
    let (title, text) = match (title.is_empty(), text.is_empty()) {
        (true, true) => return None,
        (true, false) => (name.to_owned(), text),
        (false, true) => (title, name.to_owned()),
        _ => (title, text),
    };
    Some(Message {
        app,
        title,
        text,
        logo: is_picture(picture).then(|| load_art(picture)).flatten(),
    })
}

// mostly it is only the name of an icon
fn is_picture(place: &str) -> bool {
    let end = Path::new(place).extension().and_then(|e| e.to_str());
    let known = end.is_some_and(|e| matches!(e, "png" | "jpg" | "jpeg" | "webp"));
    known && (place.starts_with('/') || place.starts_with("file://"))
}

// they can have a little html in them
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        out += &rest[..start];
        let tag = &rest[start + 1..];
        let is_tag = tag.starts_with(|c: char| c == '/' || c.is_ascii_alphabetic());
        match tag.find('>').filter(|_| is_tag) {
            Some(end) => rest = &tag[end + 1..],
            None => {
                out.push('<');
                rest = tag;
            }
        }
    }
    out += rest;
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Value;

    fn sent(app: &str, title: &str, text: &str, facts: Vec<(&str, Value)>) -> Option<Message> {
        let owned = |(key, value): (&str, Value)| (key.to_owned(), value.try_into().unwrap());
        let facts = facts.into_iter().map(owned).collect();
        let (title, text) = (title.to_owned(), text.to_owned());
        notify((
            app.to_owned(),
            0,
            String::new(),
            title,
            text,
            vec![],
            facts,
            -1,
        ))
    }

    #[test]
    fn reads_a_message() {
        let entry = vec![("desktop-entry", Value::from("org.app.Chat"))];
        let m = sent(
            "Chat",
            "Sam",
            "Are we <b>still</b> on\nfor &quot;tonight&quot;?",
            entry,
        );
        let m = m.unwrap();
        assert_eq!(m.app, "org.app.Chat");
        assert_eq!(m.title, "Sam");
        assert_eq!(m.text, "Are we still on for \"tonight\"?");
        assert_eq!(sent("Chat", "Done", "", vec![]).unwrap().text, "Chat");
    }

    #[test]
    fn leaves_out_what_nobody_needs() {
        let quiet = vec![("urgency", Value::from(0u8))];
        assert!(sent("Updater", "Checked", "", quiet).is_none());
        assert!(sent("Spotify", "A song", "A band", vec![]).is_none());
        assert!(sent("Chat", "", " ", vec![]).is_none());
    }

    #[test]
    fn a_smaller_than_sign_is_not_a_tag() {
        assert_eq!(plain("1 < 2 and <i>3</i> &lt;3"), "1 < 2 and 3 <3");
        assert_eq!(plain("a <"), "a <");
    }
}
