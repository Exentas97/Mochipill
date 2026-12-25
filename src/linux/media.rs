use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use zbus::blocking::{connection, Connection};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue};

use crate::model::{Art, Media, Service};
use crate::platform::draw::Result;
use crate::platform::http;
use crate::platform::system::now;

const POLL: Duration = Duration::from_millis(1000);
const AFTER_COMMAND: Duration = Duration::from_millis(150);
// a player that hangs should not hang us
const PATIENCE: Duration = Duration::from_secs(2);
const MAX_ART_BYTES: u64 = 16 * 1024 * 1024;
const MICROS: f64 = 1_000_000.0;

const PLAYERS: &str = "org.mpris.MediaPlayer2.";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PLACE: &str = "/org/mpris/MediaPlayer2";

type Facts = HashMap<String, OwnedValue>;

static SITE: Mutex<Option<Service>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Previous,
    PlayPause,
    Pause,
    Next,
    Seek(f64),
}

pub struct MediaWatcher {
    state: Arc<Mutex<Option<Media>>>,
    commands: Sender<Command>,
}

impl MediaWatcher {
    pub fn start(wake: impl Fn() + Send + 'static) -> Self {
        let state = Arc::new(Mutex::new(None));
        let (commands, receiver) = channel();
        let shared = state.clone();
        std::thread::spawn(move || run(&shared, &receiver, wake));
        Self { state, commands }
    }

    pub fn current(&self) -> Option<Media> {
        self.state.lock().unwrap().clone()
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }
}

// the site a browser plays from, if it says so
pub fn site() -> Option<Service> {
    *SITE.lock().unwrap()
}

pub fn bus() -> Result<Connection> {
    let bus = connection::Builder::session()?;
    Ok(bus.method_timeout(PATIENCE).build()?)
}

struct Playing {
    // its name on the bus
    player: String,
    track: Option<OwnedObjectPath>,
    media: Media,
    url: String,
}

fn run(state: &Mutex<Option<Media>>, commands: &Receiver<Command>, wake: impl Fn()) {
    let mut connection = None;
    let mut last = String::new();
    let mut art = ArtCache::default();
    let mut wait = POLL;
    loop {
        if connection.is_none() {
            connection = bus().ok();
        }
        let found = connection.as_ref().map(|bus| look(bus, &last, &mut art));
        let playing = match found {
            Some(Ok(playing)) => playing,
            _ => {
                connection = None;
                None
            }
        };
        if let Some(playing) = &playing {
            last.clone_from(&playing.player);
        }
        *SITE.lock().unwrap() = playing.as_ref().and_then(|p| service_at(&p.url));
        let media = playing.as_ref().map(|p| p.media.clone());
        let has_media = media.is_some();
        let had_media = std::mem::replace(&mut *state.lock().unwrap(), media).is_some();
        if had_media || has_media {
            wake();
        }
        match commands.recv_timeout(wait) {
            Ok(command) => {
                if let (Some(bus), Some(playing)) = (&connection, &playing) {
                    let _ = execute(bus, playing, command);
                }
                wait = AFTER_COMMAND;
            }
            Err(RecvTimeoutError::Timeout) => wait = POLL,
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn service_at(url: &str) -> Option<Service> {
    let host = url.split_once("://")?.1.split('/').next()?;
    match host.trim_start_matches("www.") {
        "youtube.com" => Some(Service::YouTube),
        "netflix.com" => Some(Service::Netflix),
        _ => None,
    }
}

// what plays now, or else what was there last
fn look(bus: &Connection, last: &str, art: &mut ArtCache) -> Result<Option<Playing>> {
    let dbus = "org.freedesktop.DBus";
    let names = bus.call_method(
        Some(dbus),
        "/org/freedesktop/DBus",
        Some(dbus),
        "ListNames",
        &(),
    )?;
    let names: Vec<String> = names.body().deserialize()?;
    let mut best: Option<(u8, String, Facts)> = None;
    for name in names {
        // playerctld only repeats the others
        if !name.starts_with(PLAYERS) || name.ends_with(".playerctld") {
            continue;
        }
        let Ok(facts) = facts(bus, &name) else {
            continue;
        };
        let status = facts.get("PlaybackStatus").and_then(text);
        let score = match status.as_deref() {
            Some("Playing") => 2,
            Some("Paused") => 0,
            _ => continue,
        };
        let score = score + u8::from(name == last);
        if best.as_ref().map_or(true, |(top, ..)| score > *top) {
            best = Some((score, name, facts));
        }
    }
    Ok(best.map(|(_, name, facts)| playing(name, &facts, art)))
}

fn facts(bus: &Connection, player: &str) -> Result<Facts> {
    let properties = Some("org.freedesktop.DBus.Properties");
    let reply = bus.call_method(Some(player), PLACE, properties, "GetAll", &PLAYER)?;
    Ok(reply.body().deserialize()?)
}

fn text(value: &OwnedValue) -> Option<String> {
    if let Ok(path) = value.downcast_ref::<ObjectPath>() {
        return Some(path.to_string());
    }
    value.downcast_ref::<&str>().ok().map(str::to_owned)
}

// players do not agree on the kind of number
fn number(value: &OwnedValue) -> Option<f64> {
    let whole = value.downcast_ref::<i64>().ok().map(|n| n as f64);
    let positive = || value.downcast_ref::<u64>().ok().map(|n| n as f64);
    whole
        .or_else(positive)
        .or_else(|| value.downcast_ref::<f64>().ok())
}

fn playing(player: String, facts: &Facts, art: &mut ArtCache) -> Playing {
    let song = facts.get("Metadata").and_then(|v| v.try_clone().ok());
    let song = song.and_then(|v| Facts::try_from(v).ok());
    let song = song.unwrap_or_default();
    let words = |key: &str| song.get(key).and_then(text).unwrap_or_default();
    let title = words("xesam:title");
    let artists = song.get("xesam:artist").and_then(|v| v.try_clone().ok());
    let artists = artists.and_then(|v| Vec::<String>::try_from(v).ok());
    let artist = artists.unwrap_or_default().join(", ");
    let seconds = |value: Option<&OwnedValue>| value.and_then(number).unwrap_or(0.0) / MICROS;
    let status = facts.get("PlaybackStatus").and_then(text);
    let can_seek = facts.get("CanSeek");
    Playing {
        track: ObjectPath::try_from(words("mpris:trackid"))
            .ok()
            .map(Into::into),
        url: words("xesam:url"),
        media: Media {
            playing: status.as_deref() == Some("Playing"),
            position: seconds(facts.get("Position")),
            duration: seconds(song.get("mpris:length")),
            sampled_at: now(),
            can_seek: can_seek.is_some_and(|v| v.downcast_ref::<bool>().unwrap_or(false)),
            art: art.get(&title, &artist, &words("mpris:artUrl")),
            app: app_of(&player),
            title,
            artist,
        },
        player,
    }
}

// "org.mpris.MediaPlayer2.firefox.instance_1_84" is firefox
fn app_of(player: &str) -> String {
    let name = player.strip_prefix(PLAYERS).unwrap_or(player);
    name.split(".instance").next().unwrap_or(name).to_owned()
}

fn execute(bus: &Connection, playing: &Playing, command: Command) -> Result<()> {
    let to = Some(playing.player.as_str());
    let method = match command {
        Command::Previous => "Previous",
        Command::PlayPause => "PlayPause",
        Command::Pause => "Pause",
        Command::Next => "Next",
        Command::Seek(seconds) => {
            let track = playing.track.as_ref().ok_or("no track to seek in")?;
            let place = (track, (seconds * MICROS) as i64);
            bus.call_method(to, PLACE, Some(PLAYER), "SetPosition", &place)?;
            return Ok(());
        }
    };
    bus.call_method(to, PLACE, Some(PLAYER), method, &())?;
    Ok(())
}

// asks a player to show itself, which also works on wayland
pub fn raise(app: &str) -> bool {
    let ask = || -> Result<()> {
        let bus = bus()?;
        let dbus = "org.freedesktop.DBus";
        let names = bus.call_method(
            Some(dbus),
            "/org/freedesktop/DBus",
            Some(dbus),
            "ListNames",
            &(),
        )?;
        let names: Vec<String> = names.body().deserialize()?;
        let ours = |name: &&String| name.starts_with(PLAYERS) && app_of(name) == app;
        let name = names.iter().find(ours).ok_or("it is gone")?;
        let whole = Some("org.mpris.MediaPlayer2");
        bus.call_method(Some(name.as_str()), PLACE, whole, "Raise", &())?;
        Ok(())
    };
    ask().is_ok()
}

// opens the file manager with this file picked out
pub fn show_file(file: &Path) -> Result<()> {
    let path = file.to_str().ok_or("a strange name")?;
    let files = "org.freedesktop.FileManager1";
    let list = (vec![format!("file://{}", encoded(path))], "");
    let place = "/org/freedesktop/FileManager1";
    bus()?.call_method(Some(files), place, Some(files), "ShowItems", &list)?;
    Ok(())
}

fn encoded(path: &str) -> String {
    let byte = |b: u8| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
            char::from(b).to_string()
        }
        _ => format!("%{b:02X}"),
    };
    path.bytes().map(byte).collect()
}

fn decoded(path: &str) -> String {
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let [first, after @ ..] = rest {
        rest = after;
        let code = after.get(..2).and_then(|two| std::str::from_utf8(two).ok());
        let code = code.and_then(|two| u8::from_str_radix(two, 16).ok());
        match (first, code) {
            (b'%', Some(byte)) => {
                bytes.push(byte);
                rest = &after[2..];
            }
            _ => bytes.push(*first),
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[derive(Default)]
struct ArtCache {
    track: Option<(String, String, String)>,
    checks: u32,
    art: Option<Arc<Art>>,
}

impl ArtCache {
    fn get(&mut self, title: &str, artist: &str, url: &str) -> Option<Arc<Art>> {
        const CHECKS: u32 = 4;
        let track = (title.to_owned(), artist.to_owned(), url.to_owned());
        if self.track.as_ref() != Some(&track) {
            self.track = Some(track);
            self.checks = 0;
            self.art = None;
        }
        // the file can come a little later than the song
        if self.art.is_none() && self.checks < CHECKS && !url.is_empty() {
            self.checks += 1;
            self.art = load_art(url);
        }
        self.art.clone()
    }
}

// from a file or from the web
pub fn load_art(place: &str) -> Option<Arc<Art>> {
    let bytes = if place.starts_with("https://") {
        http::get(place).ok()?
    } else {
        let path = match place.strip_prefix("file://") {
            Some(path) => decoded(path),
            None => place.to_owned(),
        };
        let size = std::fs::metadata(&path).ok()?.len();
        (size <= MAX_ART_BYTES).then(|| std::fs::read(&path).ok())??
    };
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let id = hasher.finish();
    Some(Arc::new(Art { id, bytes }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Value;

    fn facts_of(list: Vec<(&str, Value)>) -> Facts {
        let owned = |(key, value): (&str, Value)| (key.to_owned(), value.try_into().unwrap());
        list.into_iter().map(owned).collect()
    }

    #[test]
    fn understands_what_a_player_says() {
        let song: HashMap<&str, Value> = HashMap::from([
            ("xesam:title", Value::from("Midnight Drive")),
            ("xesam:artist", Value::from(vec!["One", "Two"])),
            ("mpris:length", Value::from(214_000_000i64)),
            ("mpris:trackid", Value::from("/track/1")),
            (
                "xesam:url",
                Value::from("https://www.youtube.com/watch?v=1"),
            ),
        ]);
        let facts = facts_of(vec![
            ("PlaybackStatus", Value::from("Playing")),
            ("Position", Value::from(83_000_000i64)),
            ("CanSeek", Value::from(true)),
            ("Metadata", Value::from(song)),
        ]);
        let name = format!("{PLAYERS}firefox.instance_1_84");
        let found = playing(name, &facts, &mut ArtCache::default());
        let media = &found.media;
        assert_eq!(media.title, "Midnight Drive");
        assert_eq!(media.artist, "One, Two");
        assert_eq!((media.position, media.duration), (83.0, 214.0));
        assert!(media.playing && media.can_seek);
        assert_eq!(media.app, "firefox");
        assert_eq!(found.track.unwrap().as_str(), "/track/1");
        assert_eq!(service_at(&found.url), Some(Service::YouTube));
    }

    #[test]
    fn a_player_can_say_almost_nothing() {
        let found = playing(
            format!("{PLAYERS}vlc"),
            &Facts::new(),
            &mut ArtCache::default(),
        );
        assert!(!found.media.playing && found.media.title.is_empty());
        assert!(found.track.is_none());
    }

    #[test]
    fn paths_survive_the_trip() {
        let path = "/home/me/S\u{e3}o Paulo 100%.png";
        assert_eq!(decoded(&encoded(path)), path);
        assert_eq!(decoded("50%"), "50%");
    }

    #[test]
    fn only_real_sites_count() {
        assert_eq!(service_at("https://example.com/youtube.com"), None);
        assert_eq!(service_at("https://music.youtube.com/"), None);
        assert_eq!(service_at(""), None);
    }
}
