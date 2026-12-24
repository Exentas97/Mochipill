//! Reads and controls whatever is playing, through the same Windows service the
//! volume flyout uses. Works with Spotify, browsers, VLC and most other players.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::core::Result;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

use crate::model::{Art, Media};
use crate::system::now;

const POLL: Duration = Duration::from_millis(1000);
/// Players need a moment to react before a command shows up in their state.
const AFTER_COMMAND: Duration = Duration::from_millis(150);
const MAX_ART_BYTES: u64 = 16 * 1024 * 1024;
const TICKS_PER_SECOND: f64 = 10_000_000.0;
/// Seconds between the Windows epoch (1601) and the Unix epoch (1970).
const EPOCH_GAP: f64 = 11_644_473_600.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Previous,
    PlayPause,
    Next,
    /// Seconds from the start.
    Seek(f64),
}

pub struct MediaWatcher {
    state: Arc<Mutex<Option<Media>>>,
    commands: Sender<Command>,
}

impl MediaWatcher {
    /// Starts the watcher. `wake` is called after every refresh that has or had media.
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

fn run(state: &Mutex<Option<Media>>, commands: &Receiver<Command>, wake: impl Fn()) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut manager = None;
    let mut art = ArtCache::default();
    let mut wait = POLL;
    loop {
        if manager.is_none() {
            manager = SessionManager::RequestAsync().and_then(|r| r.get()).ok();
        }
        let session = manager
            .as_ref()
            .and_then(|m: &SessionManager| m.GetCurrentSession().ok());
        let media = session.as_ref().and_then(|s| read(s, &mut art).ok());
        let had_media = {
            let mut current = state.lock().unwrap();
            std::mem::replace(&mut *current, media.clone()).is_some()
        };
        if had_media || media.is_some() {
            wake();
        }
        match commands.recv_timeout(wait) {
            Ok(command) => {
                if let Some(session) = &session {
                    let _ = execute(session, command);
                }
                wait = AFTER_COMMAND;
            }
            Err(RecvTimeoutError::Timeout) => wait = POLL,
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn read(session: &Session, art: &mut ArtCache) -> Result<Media> {
    let properties = session.TryGetMediaPropertiesAsync()?.get()?;
    let timeline = session.GetTimelineProperties()?;
    let playback = session.GetPlaybackInfo()?;
    let title = properties.Title()?.to_string();
    let artist = properties.Artist()?.to_string();

    let start = timeline.StartTime()?.Duration;
    let seconds = |ticks: i64| (ticks - start) as f64 / TICKS_PER_SECOND;
    let updated = timeline.LastUpdatedTime()?.UniversalTime;
    Ok(Media {
        playing: playback.PlaybackStatus()? == Status::Playing,
        position: seconds(timeline.Position()?.Duration),
        duration: seconds(timeline.EndTime()?.Duration),
        sampled_at: now() - age(updated),
        can_seek: playback.Controls()?.IsPlaybackPositionEnabled()?,
        art: art.get(&title, &artist, properties.Thumbnail().ok()),
        title,
        artist,
    })
}

/// How many seconds ago the player reported its position.
fn age(updated: i64) -> f64 {
    let unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64());
    let age = unix + EPOCH_GAP - updated as f64 / TICKS_PER_SECOND;
    // Some players never fill this in; treat nonsense as "just now".
    if updated > 0 && (0.0..86_400.0).contains(&age) {
        age
    } else {
        0.0
    }
}

fn execute(session: &Session, command: Command) -> Result<bool> {
    match command {
        Command::Previous => session.TrySkipPreviousAsync()?.get(),
        Command::PlayPause => session.TryTogglePlayPauseAsync()?.get(),
        Command::Next => session.TrySkipNextAsync()?.get(),
        Command::Seek(seconds) => {
            let start = session.GetTimelineProperties()?.StartTime()?.Duration;
            let ticks = start + (seconds * TICKS_PER_SECOND) as i64;
            session.TryChangePlaybackPositionAsync(ticks)?.get()
        }
    }
}

/// Downloads cover art once per track. Players often publish it a little after
/// the title, and may show the old cover at first, so check a few times.
#[derive(Default)]
struct ArtCache {
    track: Option<(String, String)>,
    checks: u32,
    art: Option<Arc<Art>>,
}

impl ArtCache {
    fn get(
        &mut self,
        title: &str,
        artist: &str,
        source: Option<IRandomAccessStreamReference>,
    ) -> Option<Arc<Art>> {
        const CHECKS: u32 = 4;
        let same = self
            .track
            .as_ref()
            .is_some_and(|(t, a)| t == title && a == artist);
        if !same {
            self.track = Some((title.to_owned(), artist.to_owned()));
            self.checks = 0;
            self.art = None;
        }
        if self.checks < CHECKS {
            self.checks += 1;
            if let Some(bytes) = source.and_then(|s| download(&s).ok()) {
                let mut hasher = DefaultHasher::new();
                bytes.hash(&mut hasher);
                let id = hasher.finish();
                if self.art.as_ref().map(|a| a.id) != Some(id) {
                    self.art = Some(Arc::new(Art { id, bytes }));
                }
            }
        }
        self.art.clone()
    }
}

fn download(source: &IRandomAccessStreamReference) -> Result<Vec<u8>> {
    let stream = source.OpenReadAsync()?.get()?;
    let size = stream.Size()?.min(MAX_ART_BYTES) as u32;
    let reader = DataReader::CreateDataReader(&stream)?;
    let loaded = reader.LoadAsync(size)?.get()?;
    let mut bytes = vec![0; loaded as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn age_ignores_missing_or_future_timestamps() {
        assert_eq!(age(0), 0.0);
        assert_eq!(age(i64::MAX), 0.0);
        let unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        let five_seconds_ago = ((unix + EPOCH_GAP - 5.0) * TICKS_PER_SECOND) as i64;
        assert!((age(five_seconds_ago) - 5.0).abs() < 0.5);
    }
}
