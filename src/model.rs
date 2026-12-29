use std::path::PathBuf;
use std::sync::Arc;

use crate::features::calendar::Day;
use crate::features::sensors::Readings;
use crate::features::timer::Timer;
use crate::features::weather::Weather;
use crate::platform::power::Power;
use crate::season::event::Event;
use crate::season::frost;
use crate::season::Season;
use crate::settings::Settings;
use crate::ui::layout::{self, Rect, Room};
use crate::ui::scene::Scene;
use crate::ui::water;

// seconds
const HOVER_IN: f64 = 0.12;
const HOVER_OUT: f64 = 0.25;
const BUSY: f32 = 0.9;
const CALM: f32 = 0.7;
const BUSY_FOR: f64 = 10.0;
const BUSY_NOTICE: f64 = 4.0;
const DOWNLOAD_NOTICE: f64 = 6.0;
const TIMER_NOTICE: f64 = 8.0;
pub const TIMER_STEPS: [u32; 4] = [1, 5, 10, 30];
// spots on the tools page, after the ones of the timer
pub const LOCK: usize = 6;
pub const SLEEP: usize = 7;
pub const RESTART: usize = 8;
pub const CANCEL: usize = 9;
pub const SURE: usize = 10;
const CLIPS_FADE: f64 = 0.6;
const MOST_CLIPS: usize = 5;
pub const CLEAR: usize = MOST_CLIPS;
const NONE: usize = usize::MAX;
const NEW_YEAR_NOTICE: f64 = 10.0;
const HOUR_NOTICE: f64 = 4.0;
const GREETING: f64 = 7.0;
const MESSAGE_NOTICE: f64 = 6.0;
const LOCK_NOTICE: f64 = 1.4;
const SONG_NOTICE: f64 = 3.2;
const VOLUME_NOTICE: f64 = 1.6;
const VOLUME_LINGER: f64 = 0.6;
const VOLUME_STEP: f32 = 0.02;
// wait briefly for a browser tab to reload when skipping tracks
const MEDIA_HOLD: f64 = 4.0;
// treat a session drop right at the end of a song as likely auto-play
const AUTOPLAY_WINDOW: f64 = 3.0;
const POWER_NOTICE: f64 = 3.0;
const LOW_BATTERY: u8 = 20;
// going back to a video tab looks the same as opening youtube
const VIDEO_REST: f64 = 60.0;
const TRAY_REST: f64 = 600.0;
const HOME_REST: f64 = 2.0;
// spotify swaps its window while loading
const SPOTIFY_REST: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Clock,
    Media,
    Song,
    Volume,
    Power,
    Connected,
    Note,
    Update,
    Game,
    Message,
    Call,
    Dashboard,
    Player,
    System,
    Calendar,
    Tools,
    Clipboard,
}

#[derive(Clone, Debug, Default)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub sampled_at: f64,
    pub can_seek: bool,
    // the app user model id, or the name of the exe
    pub app: String,
    pub art: Option<Arc<Art>>,
}

#[derive(Debug, PartialEq)]
pub struct Art {
    pub id: u64,
    pub bytes: Vec<u8>,
}

impl Media {
    pub fn position_at(&self, now: f64) -> f64 {
        let elapsed = if self.playing {
            (now - self.sampled_at).max(0.0)
        } else {
            0.0
        };
        (self.position + elapsed).clamp(0.0, self.duration.max(0.0))
    }

    pub fn progress_at(&self, now: f64) -> f32 {
        if self.duration > 0.0 {
            (self.position_at(now) / self.duration) as f32
        } else {
            0.0
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    pub level: f32,
    pub muted: bool,
}

impl Volume {
    pub fn percent(&self) -> u32 {
        (self.level.clamp(0.0, 1.0) * 100.0).round() as u32
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub plugged_in: bool,
    // what windows thinks is left, once it knows
    pub minutes: Option<u32>,
}

impl Battery {
    pub fn is_low(&self) -> bool {
        !self.plugged_in && self.percent <= LOW_BATTERY
    }

    pub fn is_full(&self) -> bool {
        self.plugged_in && self.percent >= 100
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    pub name: String,
    pub used: f32,
    // in bytes
    pub free: u64,
    pub total: u64,
}

impl Drive {
    // none if there is nothing in it
    pub fn new(name: String, free: u64, total: u64) -> Option<Self> {
        (total > 0).then(|| Self {
            name,
            used: (1.0 - free as f64 / total as f64).clamp(0.0, 1.0) as f32,
            free,
            total,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub cpu: f32,
    pub memory: f32,
    // all of it, in bytes
    pub memory_size: u64,
    pub sensors: Readings,
    // of the battery, if there is one
    pub charge: Option<f32>,
    // since windows started
    pub uptime_minutes: u64,
}

// what the bar in games can show
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    Cpu,
    Gpu,
    GpuHeat,
}

// everything that glides from one reading to the next
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gauge {
    Cpu,
    Memory,
    Down,
    Up,
    Charge,
    Gpu,
    GpuHeat,
    GpuMemory,
    CpuHeat,
    CpuSpeed,
    CaseHeat,
    BoardHeat,
}

pub const GAUGES: usize = 12;
pub const MOST_MEMORY: f32 = (128u64 << 30) as f32;

impl Stats {
    // in the order above, all from 0 to 1. none if it is not known, or if there is
    // something better to show in its place
    pub fn gauges(&self) -> [Option<f32>; GAUGES] {
        let sensors = &self.sensors;
        let [down, up] = sensors.network.map(|bytes| Some(speed_share(bytes)));
        let heat = |degrees: Option<f32>| degrees.map(|d| d / 100.0);
        let card = heat(sensors.card.degrees);
        let memory = sensors.gpu_memory.map(|bytes| bytes as f32 / MOST_MEMORY);
        let processor = heat(sensors.heat.processor);
        let speed = sensors.speed.map(|hertz| hertz / 1e10);
        let case = heat(sensors.heat.case);
        let board = heat(sensors.zone_degrees);
        [
            Some(self.cpu),
            Some(self.memory),
            down,
            up,
            self.charge,
            sensors.gpu,
            card,
            memory.filter(|_| card.is_none()),
            processor,
            speed.filter(|_| processor.is_none()),
            case,
            board.filter(|_| case.is_none()),
        ]
    }
}

// a gigabit fills the bar, and slow connections still show something
const GIGABIT: f32 = 125_000_000.0;

fn speed_share(bytes: f32) -> f32 {
    (bytes / GIGABIT).sqrt().min(1.0)
}

pub fn uptime_text(minutes: u64) -> String {
    let hours = minutes / 60;
    match (hours / 24, hours % 24) {
        (0, _) => minutes_text(minutes as u32),
        (1, h) => format!("1 day {h} h"),
        (d, h) => format!("{d} days {h} h"),
    }
}

pub fn minutes_text(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

pub fn speed_text(share: f32) -> String {
    let bytes = share * share * GIGABIT;
    match bytes {
        b if b >= 9_950_000.0 => format!("{:.0} MB/s", b / 1e6),
        b if b >= 999_500.0 => format!("{:.1} MB/s", b / 1e6),
        b => format!("{:.0} KB/s", b / 1e3),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Spotify,
    YouTube,
    Netflix,
    Discord,
    Steam,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Open {
    pub service: Service,
    // on the start page rather than inside a video
    pub home: bool,
}

impl Service {
    pub const ALL: [Self; 5] = [
        Self::Spotify,
        Self::YouTube,
        Self::Netflix,
        Self::Discord,
        Self::Steam,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify",
            Self::YouTube => "YouTube",
            Self::Netflix => "Netflix",
            Self::Discord => "Discord",
            Self::Steam => "Steam",
        }
    }

    fn rest(self, home: bool) -> f64 {
        match self {
            Self::Spotify => SPOTIFY_REST,
            Self::YouTube if home => HOME_REST,
            Self::YouTube | Self::Netflix => VIDEO_REST,
            // these two hide by the clock and come back all day
            Self::Discord | Self::Steam => TRAY_REST,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Update {
    #[default]
    None,
    Ready,
    Installing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Locked,
    Unlocked,
    Busy,
    Download,
    Bell,
    Star,
    Clock,
    Sun,
    Moon,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub sign: Sign,
    pub text: String,
    // shown when the notice is clicked
    pub file: Option<PathBuf>,
}

impl Note {
    pub fn new(sign: Sign, text: impl Into<String>) -> Self {
        let text = text.into();
        let file = None;
        Self { sign, text, file }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub who: String,
    pub about: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Answer,
    Decline,
}

// a notification from another app
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    // to open it with
    pub app: String,
    pub title: String,
    pub text: String,
    pub logo: Option<Arc<Art>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Locks {
    pub caps: bool,
    pub num: bool,
}

// how long something has been running hot
#[derive(Clone, Copy, Debug, Default)]
struct Busy {
    since: Option<f64>,
    told: bool,
}

impl Busy {
    // true once, after a while of it
    fn check(&mut self, share: f32, now: f64) -> bool {
        if share < CALM {
            *self = Self::default();
        } else if share < BUSY {
            self.since = None;
        } else {
            let since = *self.since.get_or_insert(now);
            if !self.told && now - since >= BUSY_FOR {
                self.told = true;
                return true;
            }
        }
        false
    }
}

#[derive(Default)]
pub struct Model {
    pub media: Option<Media>,
    last_media: Option<Media>,
    media_hold_until: f64,
    media_drop_at: Option<f64>,
    pub volume: Option<Volume>,
    pub battery: Option<Battery>,
    pub stats: Stats,
    pub update: Update,
    pub settings: Settings,
    notice: Option<(View, f64)>,
    note: Option<Note>,
    pub note_width: Option<f32>,
    locks: Option<Locks>,
    busy: [Busy; 2],
    connected: Option<(Service, f64)>,
    closed: Option<[Option<f64>; Service::ALL.len()]>,
    pointer_inside: bool,
    pointer_changed_at: f64,
    expanded: bool,
    page: Option<View>,
    pub today: Day,
    // hours since midnight, for the light in the glass
    pub daylight: f32,
    ringing: bool,
    // both kept while they fade away
    pub call: Option<Call>,
    pub reply: Option<Reply>,
    pub message: Option<Message>,
    // a full screen game is running
    pub gaming: bool,
    hour: Option<i32>,
    // months away from this one
    pub month: i32,
    // of the storage card
    drives_page: usize,
    pub timer: Timer,
    // the timer just ended
    pub ring: bool,
    weather: Option<Weather>,
    // stays a little longer, to fade away
    last_weather: Option<(Weather, String)>,
    pub asks_restart: bool,
    // newest first, and only ever kept in memory
    pub clips: Vec<String>,
    // which of them is on the clipboard now
    pub clip: Option<usize>,
    pub clips_added: usize,
    // still fading away
    pub clips_going: Vec<String>,
    clips_gone_at: f64,
    pub to_copy: Option<String>,
    // what the window should do next
    pub wish: Option<Power>,
    held: bool,
}

impl Model {
    // keep the player open briefly when skipping, so a reloading tab does not flicker away
    pub fn skipping(&mut self, now: f64) {
        self.media_hold_until = now + MEDIA_HOLD;
    }

    pub fn set_media(&mut self, media: Option<Media>, now: f64) {
        if media.is_none() {
            if let Some(old) = &self.media {
                let ending = old.playing
                    && old.duration > 0.0
                    && old.position_at(now) >= old.duration - AUTOPLAY_WINDOW;
                if now < self.media_hold_until {
                    self.media_drop_at = Some(self.media_hold_until);
                    return;
                }
                // only once, or the end of the same song would hold it again and again
                if ending && self.media_drop_at.is_none() {
                    let until = now + MEDIA_HOLD;
                    self.media_hold_until = until;
                    self.media_drop_at = Some(until);
                    return;
                }
            }
        }
        let old = std::mem::replace(&mut self.media, media);
        self.media_drop_at = None;
        if let (Some(old), Some(new)) = (&old, &self.media) {
            if !new.title.is_empty() && old.title != new.title {
                self.media_hold_until = 0.0;
                if new.playing {
                    self.notice = Some((View::Song, now + SONG_NOTICE));
                }
            }
        }
        if self.media.is_none() && old.is_some() {
            self.media_hold_until = 0.0;
            self.last_media = old;
        }
    }

    // still there while the player fades away
    pub fn seen_media(&self) -> Option<&Media> {
        self.media.as_ref().or(self.last_media.as_ref())
    }

    pub fn set_volume(&mut self, volume: Option<Volume>, now: f64) {
        // first reading is not a change
        if let (Some(old), Some(new)) = (self.volume, volume) {
            if old.percent() != new.percent() || old.muted != new.muted {
                self.notice = Some((View::Volume, now + VOLUME_NOTICE));
            }
        }
        self.volume = volume;
    }

    // steps are wheel notches, and can be fractions on a touchpad
    pub fn scroll_volume(&mut self, steps: f32, now: f64) -> Option<Volume> {
        let level = self.volume?.level + steps * VOLUME_STEP;
        self.change_volume(level, now)
    }

    pub fn change_volume(&mut self, level: f32, now: f64) -> Option<Volume> {
        self.volume?;
        let new = Volume {
            level: level.clamp(0.0, 1.0),
            muted: false,
        };
        self.volume = Some(new);
        self.notice = Some((View::Volume, now + VOLUME_NOTICE));
        Some(new)
    }

    pub fn volume_changed(&self) -> bool {
        matches!(self.notice, Some((View::Volume, _)))
    }

    pub fn set_battery(&mut self, battery: Option<Battery>, now: f64) {
        if let (Some(old), Some(new)) = (self.battery, battery) {
            let filled = new.is_full() && !old.is_full();
            let changed = old.plugged_in != new.plugged_in;
            if changed || filled || (new.is_low() && !old.is_low()) {
                self.notice = Some((View::Power, now + POWER_NOTICE));
            }
        }
        self.battery = battery;
    }

    pub fn set_services(&mut self, open: &[Open], now: f64) {
        let find = |service| open.iter().find(|o| o.service == service);
        let Some(mut closed) = self.closed else {
            let state = |service| find(service).is_none().then_some(f64::NEG_INFINITY);
            self.closed = Some(Service::ALL.map(state));
            return;
        };
        for (service, closed) in Service::ALL.into_iter().zip(&mut closed) {
            match (*closed, find(service)) {
                (Some(since), Some(open)) => {
                    if now - since > service.rest(open.home) {
                        self.announce(service, now);
                    }
                    *closed = None;
                }
                (None, None) => *closed = Some(now),
                _ => {}
            }
        }
        self.closed = Some(closed);
    }

    pub fn announce(&mut self, service: Service, now: f64) {
        self.connected = Some((service, now));
        self.notice = Some((View::Connected, now + f64::from(water::LENGTH)));
    }

    pub fn connected(&self) -> Option<(Service, f64)> {
        self.connected
    }

    pub fn hold(&mut self, held: bool) {
        self.held = held;
    }

    pub fn set_pointer(&mut self, inside: bool, now: f64) {
        let inside = inside || self.held;
        if inside != self.pointer_inside {
            self.pointer_inside = inside;
            self.pointer_changed_at = now;
        }
    }

    pub fn pointer_inside(&self) -> bool {
        self.pointer_inside
    }

    pub fn expand(&mut self) {
        self.expanded = true;
    }

    pub fn tick(&mut self, now: f64) {
        let rested = now - self.pointer_changed_at;
        // the volume stays under the pointer, so its bar can be dragged
        let on_volume = self.pointer_inside && !self.expanded && self.volume_changed();
        if on_volume {
            self.notice = Some((View::Volume, now + VOLUME_LINGER));
        } else if self.pointer_inside && rested >= HOVER_IN {
            self.expanded = true;
        } else if !self.pointer_inside && rested >= HOVER_OUT {
            self.expanded = false;
            self.page = None;
            self.month = 0;
            self.drives_page = 0;
            self.asks_restart = false;
        }
        if now >= self.clips_gone_at {
            self.clips_going.clear();
        }
        if self.timer.ran_out(now) {
            self.ring = true;
            self.tell(Note::new(Sign::Bell, "Time is up"), TIMER_NOTICE, now);
        }
        if self.notice.is_some_and(|(_, until)| now >= until) {
            self.notice = None;
        }
        if self.media_drop_at.is_some_and(|at| now >= at) {
            self.media_drop_at = None;
            self.media_hold_until = 0.0;
            self.last_media = self.media.take();
        }
    }

    pub fn room(&self) -> Room {
        let battery = if self.battery.is_some() { 40.0 } else { 0.0 };
        let seconds = if self.settings.seconds { 18.0 } else { 0.0 };
        let weather = if self.weather.is_some() {
            layout::WEATHER
        } else {
            0.0
        };
        let quote = if self.settings.quote {
            layout::QUOTE
        } else {
            0.0
        };
        let event = if self.winter_picture() {
            (layout::PICTURE - weather - quote).max(layout::WINTER)
        } else if self.event().is_some() {
            layout::EVENT
        } else {
            0.0
        };
        Room {
            clock: layout::USUAL.clock + battery + seconds,
            note: self.note_width.unwrap_or(layout::USUAL.note),
            clips: self.clips.len() as f32,
            home: weather + quote + event,
            game: self.game_width(),
        }
    }

    // the heat needs no name, so less room
    fn game_width(&self) -> f32 {
        let facts = self.game_facts();
        let heat = facts.contains(&Fact::GpuHeat);
        let named = facts.len() - usize::from(heat);
        let heat = if heat { 48.0 } else { 0.0 };
        named as f32 * layout::GAME_CELL + heat + 18.0
    }

    pub fn game_facts(&self) -> Vec<Fact> {
        let sensors = &self.stats.sensors;
        let gpu = sensors.gpu.map(|_| Fact::Gpu);
        let heat = sensors.card.degrees.map(|_| Fact::GpuHeat);
        [Some(Fact::Cpu), gpu, heat].into_iter().flatten().collect()
    }

    pub fn drives_pages(&self) -> usize {
        let drives = self.stats.sensors.drives.len();
        drives.div_ceil(layout::DRIVES).max(1)
    }

    // a drive can go away while its page is open
    pub fn drives_page(&self) -> usize {
        self.drives_page.min(self.drives_pages() - 1)
    }

    pub fn tell(&mut self, note: Note, seconds: f64, now: f64) {
        self.note = Some(note);
        self.notice = Some((View::Note, now + seconds));
    }

    pub fn note(&self) -> Option<&Note> {
        self.note.as_ref()
    }

    pub fn set_stats(&mut self, stats: Stats, now: f64) {
        let shares = [("CPU", stats.cpu), ("RAM", stats.memory)];
        self.stats = stats;
        for (busy, (name, share)) in self.busy.iter_mut().zip(shares) {
            if busy.check(share, now) && self.settings.tell_busy {
                let text = format!("{name} at {:.0}%", share * 100.0);
                self.note = Some(Note::new(Sign::Busy, text));
                self.notice = Some((View::Note, now + BUSY_NOTICE));
            }
        }
    }

    pub fn set_call(&mut self, call: Option<Call>) {
        self.ringing = call.is_some();
        self.call = call.or(self.call.take());
    }

    pub fn dismiss(&mut self) {
        self.notice = None;
    }

    pub fn received(&mut self, message: Message, now: f64) {
        self.message = Some(message);
        self.notice = Some((View::Message, now + MESSAGE_NOTICE));
    }

    pub fn downloaded(&mut self, file: PathBuf, now: f64) {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        if self.settings.tell_downloads {
            let mut note = Note::new(Sign::Download, format!("Downloaded {name}"));
            note.file = Some(file);
            self.tell(note, DOWNLOAD_NOTICE, now);
        }
    }

    // a notice that can be clicked does not make way for the pointer
    pub fn clickable(&self) -> Option<&PathBuf> {
        self.note.as_ref().and_then(|note| note.file.as_ref())
    }

    pub fn set_locks(&mut self, locks: Locks, now: f64) {
        let Some(old) = self.locks.replace(locks) else {
            return;
        };
        if !self.settings.tell_locks {
            return;
        }
        for (name, was, is) in [
            ("Caps Lock", old.caps, locks.caps),
            ("Num Lock", old.num, locks.num),
        ] {
            if was != is {
                let (sign, state) = if is {
                    (Sign::Locked, "on")
                } else {
                    (Sign::Unlocked, "off")
                };
                self.tell(Note::new(sign, format!("{name} {state}")), LOCK_NOTICE, now);
            }
        }
    }

    pub fn pages(&self) -> Vec<View> {
        let player = self.media.is_some().then_some(View::Player);
        let pages = [View::Dashboard, View::System, View::Calendar, View::Tools];
        let clipboard = self.settings.clipboard.then_some(View::Clipboard);
        player.into_iter().chain(pages).chain(clipboard).collect()
    }

    // what can be pressed on the open page, besides the player
    pub fn spots(&self) -> Vec<(usize, Rect)> {
        let rects = match self.view() {
            View::Calendar => layout::month_arrows().to_vec(),
            View::System if self.drives_pages() > 1 => {
                let gone = if self.stats.sensors.gpu.is_some() {
                    0.0
                } else {
                    1.0
                };
                vec![layout::storage_card(gone)]
            }
            View::Call => layout::call_buttons().to_vec(),
            View::Clipboard if !self.clips.is_empty() => {
                let rows = (0..self.clips.len()).map(layout::clip_row).enumerate();
                return rows.chain([(CLEAR, layout::clear_button())]).collect();
            }
            View::Tools => {
                let timer = layout::timer_buttons().into_iter().enumerate();
                let power = layout::power_buttons().into_iter();
                let power = if self.asks_restart {
                    power.zip([NONE, SURE, CANCEL])
                } else {
                    power.zip([LOCK, SLEEP, RESTART])
                };
                let power = power.map(|(rect, spot)| (spot, rect));
                return timer
                    .chain(power.filter(|(spot, _)| *spot != NONE))
                    .collect();
            }
            _ => Vec::new(),
        };
        rects.into_iter().enumerate().collect()
    }

    pub fn spot_at(&self, point: (f32, f32)) -> Option<usize> {
        let found = self.spots().into_iter().find(|(_, r)| r.contains(point));
        found.map(|(spot, _)| spot)
    }

    pub fn press(&mut self, spot: usize, now: f64) {
        match (self.view(), spot) {
            (View::Call, 0) => self.reply = Some(Reply::Answer),
            (View::Call, _) => self.reply = Some(Reply::Decline),
            (View::Calendar, _) => self.month += [-1, 1][spot],
            (View::System, _) => self.drives_page = (self.drives_page() + 1) % self.drives_pages(),
            (View::Clipboard, CLEAR) => {
                self.clips_going = std::mem::take(&mut self.clips);
                self.clips_gone_at = now + CLIPS_FADE;
                self.clip = None;
            }
            (View::Clipboard, _) => self.to_copy = self.clips.get(spot).cloned(),
            (View::Tools, 0..=3) => {
                let minutes = f64::from(TIMER_STEPS[spot]);
                self.timer.add(minutes * 60.0, now);
            }
            (View::Tools, 4) => self.timer.pause_or_go(now),
            (View::Tools, 5) => self.timer = Timer::default(),
            (View::Tools, LOCK) => self.wish = Some(Power::Lock),
            (View::Tools, SLEEP) => self.wish = Some(Power::Sleep),
            (View::Tools, RESTART) => self.asks_restart = true,
            (View::Tools, CANCEL) => self.asks_restart = false,
            (View::Tools, SURE) => {
                self.asks_restart = false;
                self.wish = Some(Power::Restart);
            }
            _ => {}
        }
    }

    pub fn set_weather(&mut self, weather: Option<Weather>) {
        self.weather = weather;
        if let (Some(weather), Some(place)) = (weather, &self.settings.place) {
            self.last_weather = Some((weather, place.name.clone()));
        }
    }

    pub fn has_weather(&self) -> bool {
        self.weather.is_some()
    }

    pub fn weather(&self) -> Option<&(Weather, String)> {
        self.last_weather.as_ref()
    }

    pub fn season(&self) -> Option<Season> {
        let on = self.settings.seasons;
        on.then(|| Season::on(self.today)).flatten()
    }

    pub fn event(&self) -> Option<Event> {
        let on = self.settings.seasons;
        on.then(|| Event::on(self.today)).flatten()
    }

    // the picture takes the place of the snowman, but not of the countdown;
    // new year's day has a picture of its own, on every system
    pub fn winter_picture(&self) -> bool {
        self.new_year_picture()
            || cfg!(windows) && self.frosty() && self.event() != Some(Event::Countdown)
    }

    pub fn new_year_picture(&self) -> bool {
        self.event() == Some(Event::NewYear)
    }

    // snow is falling on the small pill
    pub fn frosty(&self) -> bool {
        self.settings.seasons && frost::is_winter(self.today.month)
    }

    pub fn greet(&mut self, hour: i32, now: f64) {
        let (sign, text) = match hour {
            5..=11 => (Sign::Sun, "Good morning"),
            12..=17 => (Sign::Sun, "Good afternoon"),
            _ => (Sign::Moon, "Good evening"),
        };
        self.tell(Note::new(sign, text), GREETING, now);
    }

    // true when it should also be heard
    pub fn strike(&mut self, hour: i32, minute: i32, time: &str, now: f64) -> bool {
        let was = self.hour.replace(hour);
        let new = was.is_some_and(|was| was != hour) && minute == 0;
        if !new || !self.settings.chime {
            return false;
        }
        // midnight on new year has its own notice
        if self.note.is_none() {
            self.tell(Note::new(Sign::Clock, time.to_owned()), HOUR_NOTICE, now);
        }
        true
    }

    pub fn set_today(&mut self, today: Day, now: f64) {
        let was = std::mem::replace(&mut self.today, today);
        let new_year = was.year != 0 && was.year + 1 == today.year;
        if new_year && self.settings.seasons {
            let text = format!("Happy New Year {}", today.year);
            self.tell(Note::new(Sign::Star, text), NEW_YEAR_NOTICE, now);
        }
    }

    pub fn scene(&self) -> Option<Scene> {
        // it always snows on the home page at Christmas
        if self.season() == Some(Season::Christmas) {
            return Some(Scene::Snow);
        }
        let weather = self.weather.filter(|_| self.settings.effects);
        let scene = weather.and_then(Scene::of);
        scene.filter(|scene| {
            !(self.new_year_picture() && *scene == Scene::Snow && !layout::is_small(self.view()))
        })
    }

    pub fn weather_text(&self) -> String {
        let Some((weather, _)) = self.weather() else {
            return String::new();
        };
        let degrees = if self.settings.fahrenheit {
            weather.celsius * 1.8 + 32.0
        } else {
            weather.celsius
        };
        // no "-0"
        let degrees = degrees.round() as i32;
        format!("{degrees}\u{b0}  {}", weather.sky.name())
    }

    pub fn copied(&mut self, text: Option<String>) {
        let Some(text) = text.filter(|_| self.settings.clipboard) else {
            self.clip = None;
            return;
        };
        self.clip = self.clips.iter().position(|clip| *clip == text);
        if self.clip.is_none() {
            self.clips_going.clear();
            self.clips.insert(0, text);
            self.clips.truncate(MOST_CLIPS);
            self.clip = Some(0);
            self.clips_added += 1;
        }
    }

    pub fn forget_clips(&mut self) {
        self.clips.clear();
        self.clips_going.clear();
        self.clip = None;
    }

    pub fn turn_to(&mut self, page: View) {
        self.asks_restart = false;
        self.page = Some(page);
    }

    fn open_page(&self) -> View {
        let pages = self.pages();
        self.page.filter(|p| pages.contains(p)).unwrap_or(pages[0])
    }

    pub fn is_playing(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.playing)
    }

    pub fn waiting(&self) -> bool {
        self.notice.is_some()
            || self.media_drop_at.is_some()
            || self.pointer_inside != self.expanded
    }

    pub fn view(&self) -> View {
        if self.gaming {
            return View::Game;
        }
        if self.ringing {
            return View::Call;
        }
        if self.update != Update::None {
            // stays put under the pointer, so it can be clicked
            return self.notice.map_or(View::Update, |(view, _)| view);
        }
        match (self.expanded, &self.notice) {
            (true, Some((View::Message, _))) => View::Message,
            (true, Some((View::Note, _))) if self.clickable().is_some() => View::Note,
            (true, _) => self.open_page(),
            (false, Some((View::Song, _))) if !self.is_playing() => View::Clock,
            (false, Some((view, _))) => *view,
            (false, None) if self.is_playing() => View::Media,
            (false, None) => View::Clock,
        }
    }
}

pub fn track_time(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn accent(bgra: &[u8]) -> Option<[f32; 3]> {
    let mut sum = [0.0f32; 3];
    let mut weight = 0.0f32;
    for p in bgra.chunks_exact(4) {
        let rgb = [p[2], p[1], p[0]].map(|c| f32::from(c) / 255.0);
        let max = rgb.iter().copied().fold(0.0, f32::max);
        let min = rgb.iter().copied().fold(1.0, f32::min);
        let w = (max - min) * (max - min);
        for (total, c) in sum.iter_mut().zip(rgb) {
            *total += c * w;
        }
        weight += w;
    }
    let pixels = (bgra.len() / 4).max(1) as f32;
    if weight / pixels < 0.002 {
        return None;
    }
    let rgb = sum.map(|c| c / weight);
    let max = rgb.iter().copied().fold(0.0, f32::max).max(0.01);
    Some(rgb.map(|c| (c / max * 0.95).max(0.25)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::weather::{Place, Sky};

    fn volume(level: f32) -> Option<Volume> {
        Some(Volume {
            level,
            muted: false,
        })
    }

    fn battery(percent: u8, plugged_in: bool) -> Option<Battery> {
        Some(Battery {
            percent,
            plugged_in,
            ..Default::default()
        })
    }

    fn song(playing: bool) -> Option<Media> {
        Some(Media {
            playing,
            position: 10.0,
            duration: 100.0,
            sampled_at: 5.0,
            ..Media::default()
        })
    }

    #[test]
    fn first_readings_are_silent() {
        let mut m = Model::default();
        m.set_volume(volume(0.5), 0.0);
        m.set_battery(battery(10, false), 0.0);
        assert_eq!(m.view(), View::Clock);
    }

    #[test]
    fn volume_change_shows_then_expires() {
        let mut m = Model::default();
        m.set_volume(volume(0.5), 0.0);
        m.set_volume(volume(0.6), 1.0);
        assert_eq!(m.view(), View::Volume);
        m.tick(1.0 + VOLUME_NOTICE);
        assert_eq!(m.view(), View::Clock);
        assert!(!m.waiting());
    }

    #[test]
    fn battery_notices() {
        let mut m = Model::default();
        m.set_battery(battery(50, false), 0.0);
        m.set_battery(battery(49, false), 1.0);
        assert_eq!(m.view(), View::Clock, "ordinary drain is not news");
        m.set_battery(battery(49, true), 2.0);
        assert_eq!(m.view(), View::Power, "plugged in");
        m.tick(10.0);
        m.set_battery(battery(21, false), 11.0);
        m.tick(20.0);
        m.set_battery(battery(20, false), 21.0);
        assert_eq!(m.view(), View::Power, "low battery");
        m.tick(30.0);
        m.set_battery(battery(19, false), 31.0);
        assert_eq!(m.view(), View::Clock, "low battery is announced once");
    }

    #[test]
    fn announces_services_when_they_open() {
        use Service::{Spotify, YouTube};
        let video = |service| Open {
            service,
            home: false,
        };
        let mut m = Model::default();
        m.set_services(&[video(Spotify)], 0.0);
        assert_eq!(m.view(), View::Clock, "already open at the start");
        m.set_services(&[video(Spotify), video(YouTube)], 1.0);
        assert_eq!(m.view(), View::Connected);
        assert_eq!(m.connected(), Some((YouTube, 1.0)));
        m.tick(10.0);
        assert_eq!(m.view(), View::Clock, "it goes away by itself");
        m.set_services(&[video(Spotify)], 11.0);
        m.set_services(&[video(Spotify), video(YouTube)], 30.0);
        assert_eq!(m.view(), View::Clock, "only changed tabs");
        m.set_services(&[], 31.0);
        m.set_services(&[video(Spotify)], 33.0);
        assert_eq!(m.view(), View::Clock, "only replaced its window");
        m.set_services(&[video(Spotify)], 9000.0);
        assert_eq!(m.view(), View::Clock, "the computer was asleep");
        m.set_services(&[], 9001.0);
        m.set_services(&[video(Spotify)], 9010.0);
        assert_eq!(m.connected(), Some((Spotify, 9010.0)), "opened again");
        m.tick(9020.0);
        m.set_services(&[video(Spotify), video(YouTube)], 9100.0);
        assert_eq!(m.view(), View::Connected, "back after a while");
    }

    #[test]
    fn reopening_youtube_is_announced_but_changing_tabs_is_not() {
        let youtube = |home| {
            [Open {
                service: Service::YouTube,
                home,
            }]
        };
        let mut m = Model::default();
        m.set_services(&[], 0.0);
        m.set_services(&youtube(true), 10.0);
        assert_eq!(m.connected(), Some((Service::YouTube, 10.0)));
        m.set_services(&[], 14.0);
        m.set_services(&youtube(true), 18.0);
        assert_eq!(m.connected(), Some((Service::YouTube, 18.0)), "reopened");
        m.set_services(&youtube(false), 25.0);
        m.set_services(&[], 30.0);
        m.set_services(&youtube(false), 50.0);
        assert_eq!(m.connected(), Some((Service::YouTube, 18.0)), "other tab");
        m.set_services(&youtube(true), 60.0);
        assert_eq!(m.connected(), Some((Service::YouTube, 18.0)), "same tab");
    }

    #[test]
    fn update_stays_until_dealt_with() {
        let mut m = Model {
            update: Update::Ready,
            media: song(true),
            ..Model::default()
        };
        assert_eq!(m.view(), View::Update);
        m.set_pointer(true, 1.0);
        m.tick(2.0);
        assert_eq!(m.view(), View::Update, "does not open under the pointer");
        m.set_volume(volume(0.5), 3.0);
        m.set_volume(volume(0.6), 4.0);
        assert_eq!(m.view(), View::Volume);
        m.tick(4000.0);
        assert_eq!(m.view(), View::Update, "still there");
        m.update = Update::None;
        assert_eq!(m.view(), View::Player);
    }

    #[test]
    fn scrolling_changes_the_volume() {
        let mut m = Model::default();
        assert_eq!(m.scroll_volume(1.0, 0.0), None, "no speakers");
        m.set_volume(volume(0.5), 0.0);
        let level = |v: Option<Volume>| v.unwrap().level;
        assert!((level(m.scroll_volume(2.0, 1.0)) - 0.54).abs() < 0.001);
        assert!((level(m.scroll_volume(-0.5, 1.0)) - 0.53).abs() < 0.001);
        assert_eq!(m.view(), View::Volume);
        assert_eq!(level(m.scroll_volume(-99.0, 1.0)), 0.0);
        assert_eq!(level(m.scroll_volume(99.0, 1.0)), 1.0);
        assert!(m.volume_changed());
        m.tick(3.0);
        assert!(!m.volume_changed());
    }

    #[test]
    fn brushing_past_does_not_expand() {
        let mut m = Model::default();
        m.set_pointer(true, 1.0);
        m.tick(1.05);
        m.set_pointer(false, 1.08);
        m.tick(1.5);
        assert_eq!(m.view(), View::Clock);
    }

    #[test]
    fn hover_expands_and_leaving_collapses() {
        let mut m = Model::default();
        m.set_pointer(true, 1.0);
        assert!(m.waiting());
        m.tick(1.2);
        assert_eq!(m.view(), View::Dashboard);
        m.media = song(false);
        assert_eq!(m.view(), View::Player);
        m.set_pointer(false, 2.0);
        m.tick(2.1);
        assert_eq!(m.view(), View::Player, "short grace period");
        m.tick(2.3);
        assert_eq!(m.view(), View::Clock, "paused media does not hold the pill");
    }

    #[test]
    fn stays_open_while_held() {
        let mut m = Model::default();
        m.hold(true);
        m.set_pointer(false, 1.0);
        m.tick(1.2);
        m.set_pointer(false, 9.0);
        m.tick(9.0);
        assert_eq!(m.view(), View::Dashboard);
        m.hold(false);
        m.set_pointer(false, 10.0);
        m.tick(10.3);
        assert_eq!(m.view(), View::Clock);
    }

    #[test]
    fn position_advances_only_while_playing() {
        assert_eq!(song(true).unwrap().position_at(15.0), 20.0);
        assert_eq!(song(false).unwrap().position_at(15.0), 10.0);
        assert_eq!(song(true).unwrap().position_at(9999.0), 100.0);
        assert_eq!(Media::default().progress_at(1.0), 0.0);
    }

    #[test]
    fn formats_track_time() {
        assert_eq!(track_time(0.0), "0:00");
        assert_eq!(track_time(65.9), "1:05");
        assert_eq!(track_time(3661.0), "1:01:01");
        assert_eq!(track_time(-3.0), "0:00");
    }

    #[test]
    fn accent_follows_colour_and_ignores_grey() {
        assert_eq!(accent(&[128, 128, 128, 255].repeat(16)), None);
        assert_eq!(accent(&[]), None);
        let mut image = [20, 20, 20, 255].repeat(12);
        image.extend([0, 0, 200, 255].repeat(4));
        let [r, g, b] = accent(&image).unwrap();
        assert!(r > 0.9 && g < 0.4 && b < 0.4);
    }

    #[test]
    fn remembers_the_song_that_just_ended() {
        let mut m = Model::default();
        m.set_media(song(true), 0.0);
        m.set_media(None, 1.0);
        assert!(m.media.is_none() && m.seen_media().is_some());
    }

    #[test]
    fn volume_pill_waits_for_the_pointer() {
        let mut m = Model::default();
        m.set_volume(volume(0.5), 0.0);
        m.set_volume(volume(0.6), 1.0);
        m.set_pointer(true, 1.5);
        m.tick(9.0);
        assert_eq!(m.view(), View::Volume);
        assert_eq!(m.change_volume(0.9, 9.0), volume(0.9));
        m.set_pointer(false, 10.0);
        m.tick(10.1);
        assert_eq!(m.view(), View::Volume);
        m.tick(11.0);
        assert_eq!(m.view(), View::Clock);
    }

    #[test]
    fn a_new_song_is_announced() {
        let named = |title: &str, playing| {
            let title = title.to_owned();
            song(playing).map(|m| Media { title, ..m })
        };
        let mut m = Model::default();
        m.set_media(named("One", true), 0.0);
        assert_eq!(m.view(), View::Media, "nothing before it");
        m.set_media(named("Two", true), 1.0);
        assert_eq!(m.view(), View::Song);
        m.set_media(named("Two", false), 2.0);
        assert_eq!(m.view(), View::Clock, "paused");
        m.set_media(named("Two", true), 2.5);
        m.tick(9.0);
        assert_eq!(m.view(), View::Media);
        m.set_media(named("Three", false), 10.0);
        assert_eq!(m.view(), View::Clock);
    }

    #[test]
    fn pages_last_until_it_closes() {
        let mut m = Model::default();
        m.expand();
        assert_eq!(m.view(), View::Dashboard);
        m.turn_to(View::System);
        assert_eq!(m.view(), View::System);
        m.set_media(song(true), 0.0);
        assert_eq!(m.view(), View::System, "stays where you were");
        m.turn_to(View::Player);
        m.set_media(None, 1.0);
        assert_eq!(m.view(), View::Dashboard, "nothing left to play");
        m.turn_to(View::System);
        m.tick(100.0);
        m.expand();
        assert_eq!(m.view(), View::Dashboard);
    }

    #[test]
    fn skipping_a_reloading_tab_keeps_the_player_open() {
        let named = |title: &str, playing| {
            let title = title.to_owned();
            song(playing).map(|m| Media { title, ..m })
        };
        let mut m = Model::default();
        m.set_pointer(true, 0.0);
        m.expand();
        m.set_media(named("One", true), 0.0);
        m.turn_to(View::Player);
        m.skipping(1.0);
        // the old page unloads, briefly clearing the session
        m.set_media(None, 1.2);
        assert_eq!(m.view(), View::Player);
        assert!(m.waiting());
        // the new page loads before the hold ends
        m.set_media(named("Two", true), 1.8);
        assert_eq!(m.view(), View::Player);
        assert_eq!(m.media.as_ref().unwrap().title, "Two");
        assert!(m.media_drop_at.is_none());

        // if nothing ever comes back, it closes after the hold
        m.skipping(5.0);
        m.set_media(None, 5.2);
        assert_eq!(m.view(), View::Player);
        m.tick(9.5);
        assert_eq!(m.view(), View::Dashboard);
        assert!(m.media.is_none());

        // a session drop right at the end of a track waits for auto-play too
        let ending = Some(Media {
            title: "Three".to_owned(),
            playing: true,
            position: 99.0,
            duration: 100.0,
            sampled_at: 10.0,
            ..Media::default()
        });
        m.set_media(ending.clone(), 10.0);
        m.turn_to(View::Player);
        m.set_media(None, 10.5);
        assert_eq!(m.view(), View::Player);
        m.set_media(named("Four", true), 11.2);
        assert_eq!(m.view(), View::Player);
        assert_eq!(m.media.as_ref().unwrap().title, "Four");

        // but not longer than once, however often it hears that nothing plays
        let ending = ending.map(|m| Media {
            sampled_at: 20.0,
            ..m
        });
        m.set_media(ending, 20.0);
        m.set_media(None, 20.5);
        m.set_media(None, 22.0);
        assert!(m.media.is_some());
        m.set_media(None, 24.6);
        assert!(m.media.is_none());
    }

    #[test]
    fn speeds_read_the_same_after_the_bar() {
        let read = |bytes| speed_text(speed_share(bytes));
        assert_eq!(read(0.0), "0 KB/s");
        assert_eq!(read(340_000.0), "340 KB/s");
        assert_eq!(read(999_900.0), "1.0 MB/s");
        assert_eq!(read(2_400_000.0), "2.4 MB/s");
        assert_eq!(read(48_000_000.0), "48 MB/s");
        assert!(speed_share(9e9) <= 1.0);
    }

    #[test]
    fn caps_lock_is_shown_when_it_changes() {
        let locks = |caps| Locks { caps, num: true };
        let mut m = Model::default();
        m.set_locks(locks(true), 0.0);
        assert_eq!(m.view(), View::Clock, "it was already on");
        m.set_locks(locks(false), 1.0);
        assert_eq!(m.view(), View::Note);
        assert_eq!(m.note().unwrap().text, "Caps Lock off");
        m.tick(5.0);
        assert_eq!(m.view(), View::Clock);
        m.settings.tell_locks = false;
        m.set_locks(locks(true), 6.0);
        assert_eq!(m.view(), View::Clock);
    }

    #[test]
    fn a_full_battery_is_announced_once() {
        let battery = |percent| {
            Some(Battery {
                percent,
                plugged_in: true,
                ..Default::default()
            })
        };
        let mut m = Model::default();
        m.set_battery(battery(99), 0.0);
        assert_eq!(m.view(), View::Clock);
        m.set_battery(battery(100), 1.0);
        assert_eq!(m.view(), View::Power);
        m.tick(60.0);
        m.set_battery(battery(100), 61.0);
        assert_eq!(m.view(), View::Clock);
    }

    #[test]
    fn better_readings_take_the_place_of_others() {
        let mut stats = Stats::default();
        stats.sensors.speed = Some(4.1e9);
        stats.sensors.zone_degrees = Some(40.0);
        let known = |stats: &Stats, gauge: Gauge| stats.gauges()[gauge as usize].is_some();
        assert!(known(&stats, Gauge::CpuSpeed) && known(&stats, Gauge::BoardHeat));
        assert!(!known(&stats, Gauge::Gpu) && !known(&stats, Gauge::Charge));
        stats.sensors.heat.processor = Some(51.0);
        stats.sensors.heat.case = Some(42.0);
        assert!(!known(&stats, Gauge::CpuSpeed) && !known(&stats, Gauge::BoardHeat));
        assert!(known(&stats, Gauge::CpuHeat) && known(&stats, Gauge::CaseHeat));
        assert_eq!(Gauge::BoardHeat as usize + 1, GAUGES);
    }

    #[test]
    fn many_drives_have_pages() {
        let mut m = Model::default();
        m.turn_to(View::System);
        m.expand();
        let plug = |m: &mut Model, count: usize| {
            let drive = |i| Drive::new(format!("{i}"), 1, 2).unwrap();
            m.stats.sensors.drives = (0..count).map(drive).collect();
        };
        plug(&mut m, 6);
        assert_eq!((m.drives_pages(), m.spots().len()), (1, 0));
        plug(&mut m, 14);
        assert_eq!((m.view(), m.drives_pages()), (View::System, 3));
        let card = layout::storage_card(1.0);
        let spot = m.spot_at((card.center_x(), card.y + 9.0)).unwrap();
        for page in [1, 2, 0, 1, 2] {
            m.press(spot, 0.0);
            assert_eq!(m.drives_page(), page);
        }
        plug(&mut m, 7);
        assert_eq!(m.drives_page(), 1, "the last page went away");
        plug(&mut m, 0);
        assert_eq!(m.drives_page(), 0);
    }

    #[test]
    fn times_are_short() {
        assert_eq!(minutes_text(45), "45 min");
        assert_eq!(minutes_text(120), "2 h");
        assert_eq!(minutes_text(200), "3 h 20 min");
        assert_eq!(uptime_text(75), "1 h 15 min");
        assert_eq!(uptime_text(24 * 60 + 65), "1 day 1 h");
        assert_eq!(uptime_text(50 * 60), "2 days 2 h");
    }

    #[test]
    fn warns_once_when_the_computer_stays_busy() {
        let stats = |cpu| Stats {
            cpu,
            ..Default::default()
        };
        let mut m = Model::default();
        for second in 0..10 {
            m.set_stats(stats(0.95), second.into());
            assert_eq!(m.view(), View::Clock, "could be over in a moment");
        }
        m.set_stats(stats(0.95), 10.0);
        assert_eq!(m.view(), View::Note);
        assert_eq!(m.note().unwrap().text, "CPU at 95%");
        m.tick(20.0);
        for second in 20..60 {
            m.set_stats(stats([0.8, 0.95][second as usize % 2]), second.into());
            assert_eq!(m.view(), View::Clock, "already said");
        }
        m.set_stats(stats(0.1), 60.0);
        m.set_stats(stats(1.0), 61.0);
        m.set_stats(stats(1.0), 71.0);
        assert_eq!(m.view(), View::Note, "busy again");
    }

    #[test]
    fn a_finished_download_waits_for_a_click() {
        let mut m = Model::default();
        m.downloaded(PathBuf::from("C:/files/report.pdf"), 0.0);
        assert_eq!(m.note().unwrap().text, "Downloaded report.pdf");
        m.expand();
        assert_eq!(m.view(), View::Note);
        assert!(m.clickable().is_some());
        m.tick(20.0);
        assert_ne!(m.view(), View::Note);
    }

    #[test]
    fn timer_rings_when_it_ends() {
        let mut m = Model::default();
        m.expand();
        m.turn_to(View::Tools);
        let five = layout::timer_buttons()[1];
        let spot = m.spot_at((five.center_x(), five.y + 3.0));
        m.press(spot.unwrap(), 0.0);
        assert_eq!(m.timer.left(0.0), 300.0);
        m.tick(299.0);
        assert!(!m.ring);
        m.tick(300.0);
        assert!(m.ring);
        assert_eq!(m.note().unwrap().text, "Time is up");
        assert_eq!(m.view(), View::Note);
    }

    #[test]
    fn restart_needs_a_second_click_somewhere_else() {
        let mut m = Model::default();
        m.expand();
        m.turn_to(View::Tools);
        let [_, middle, right] = layout::power_buttons().map(|r| (r.center_x(), r.y + 5.0));
        let click = |m: &mut Model, at| {
            if let Some(spot) = m.spot_at(at) {
                m.press(spot, 0.0);
            }
        };
        click(&mut m, right);
        assert_eq!(m.wish, None);
        assert!(m.asks_restart);
        click(&mut m, middle);
        assert_eq!(m.wish, Some(Power::Restart));

        m.wish = None;
        click(&mut m, right);
        click(&mut m, right);
        assert_eq!(m.wish, None, "a double click only cancels");
        assert!(!m.asks_restart);
    }

    #[test]
    fn remembers_the_last_few_copied_texts() {
        let mut m = Model::default();
        for text in ["a", "b", "c", "d", "e", "f"] {
            m.copied(Some(text.to_owned()));
        }
        assert_eq!(m.clips, ["f", "e", "d", "c", "b"]);
        m.copied(Some("d".to_owned()));
        assert_eq!((m.clips.len(), m.clip), (5, Some(2)), "stays where it was");
        m.copied(None);
        assert_eq!(
            (m.clips.len(), m.clip),
            (5, None),
            "a picture or a password"
        );
        m.expand();
        m.turn_to(View::Clipboard);
        m.press(1, 0.0);
        assert_eq!(m.to_copy.as_deref(), Some("e"));
        m.press(CLEAR, 0.0);
        assert!(m.clips.is_empty());
        m.tick(1.0);
        assert!(m.clips_going.is_empty(), "really gone");
        m.settings.clipboard = false;
        m.copied(Some("x".to_owned()));
        assert!(m.clips.is_empty() && !m.pages().contains(&View::Clipboard));
    }

    #[test]
    fn weather_is_told_in_both_units() {
        let mut m = Model::default();
        assert_eq!(m.weather_text(), "");
        m.settings.place = Some(Place::default());
        m.set_weather(Some(Weather {
            celsius: -0.4,
            sky: Sky::Snow,
            day: true,
        }));
        assert_eq!(m.weather_text(), "0\u{b0}  Snow");
        m.settings.fahrenheit = true;
        assert_eq!(m.weather_text(), "31\u{b0}  Snow");
        assert!(m.room().home > 0.0);
    }

    #[test]
    fn the_last_days_of_the_year_get_room_of_their_own() {
        let day = |month, day| Day {
            year: 2026,
            month,
            day,
        };
        let mut m = Model::default();
        m.settings.quote = false;
        m.set_today(day(12, 25), 0.0);
        assert_eq!(m.scene(), Some(Scene::Snow));
        let room = if cfg!(windows) {
            layout::PICTURE
        } else {
            layout::EVENT
        };
        assert_eq!((m.event(), m.room().home), (Some(Event::Snowman), room));
        m.set_today(day(12, 28), 1.0);
        assert_eq!((m.event(), m.scene()), (Some(Event::Penguin), None));
        m.set_today(day(12, 23), 2.0);
        let room = if cfg!(windows) { layout::PICTURE } else { 0.0 };
        assert_eq!((m.event(), m.room().home), (None, room));
        m.set_today(day(12, 25), 3.0);
        m.settings.seasons = false;
        assert_eq!((m.event(), m.room().home), (None, 0.0));
    }

    #[test]
    fn a_new_year_is_welcomed_at_midnight() {
        let day = |year, month, day| Day { year, month, day };
        let mut m = Model::default();
        m.set_today(day(2026, 12, 31), 0.0);
        assert_eq!(m.view(), View::Clock, "only just started");
        assert_eq!(m.season(), Some(Season::NewYear));
        m.set_today(day(2027, 1, 1), 60.0);
        assert_eq!(m.note().unwrap().text, "Happy New Year 2027");
        m.settings.seasons = false;
        assert_eq!((m.season(), m.scene()), (None, None));
    }

    #[test]
    fn the_hour_strikes_once_and_only_on_time() {
        let mut m = Model::default();
        m.settings.chime = true;
        assert!(!m.strike(3, 0, "3:00 AM", 0.0), "only just started");
        assert!(!m.strike(3, 1, "3:01 AM", 60.0));
        assert!(m.strike(4, 0, "4:00 AM", 3600.0));
        assert_eq!(m.note().unwrap().text, "4:00 AM");
        assert!(!m.strike(4, 0, "4:00 AM", 3601.0));
        assert!(!m.strike(9, 12, "9:12 AM", 9000.0), "it was asleep");
        m.settings.chime = false;
        assert!(!m.strike(10, 0, "10:00 AM", 12000.0));
    }

    #[test]
    fn greets_by_the_time_of_day() {
        let mut m = Model::default();
        for (hour, text) in [
            (6, "morning"),
            (12, "afternoon"),
            (20, "evening"),
            (2, "evening"),
        ] {
            m.greet(hour, 0.0);
            assert_eq!(m.note().unwrap().text, format!("Good {text}"));
        }
        assert_eq!(m.view(), View::Note);
        m.tick(20.0);
        assert_eq!(m.view(), View::Clock);
    }

    #[test]
    fn nothing_covers_the_bar_in_a_game() {
        let mut m = Model {
            gaming: true,
            media: song(true),
            ..Model::default()
        };
        m.set_pointer(true, 0.0);
        m.tick(5.0);
        m.greet(9, 5.0);
        assert_eq!(m.view(), View::Game);
        assert_eq!(m.game_facts().len(), 1, "only what windows gives");
        m.gaming = false;
        assert_ne!(m.view(), View::Game);
    }

    #[test]
    fn a_message_can_be_clicked_before_it_leaves() {
        let mut m = Model::default();
        let message = Message {
            app: "Chat".to_owned(),
            title: "Sam".to_owned(),
            text: "see you at 8".to_owned(),
            logo: None,
        };
        m.received(message, 0.0);
        m.set_pointer(true, 1.0);
        m.tick(2.0);
        assert_eq!(m.view(), View::Message, "does not open under the pointer");
        m.set_pointer(false, 3.0);
        m.tick(20.0);
        assert_eq!(m.view(), View::Clock);
    }

    #[test]
    fn a_call_stays_until_it_stops_ringing() {
        let mut m = Model::default();
        let call = Call {
            who: "Sam".to_owned(),
            about: "Incoming call".to_owned(),
        };
        m.set_call(Some(call));
        m.set_pointer(true, 0.0);
        m.tick(500.0);
        assert_eq!(m.view(), View::Call);
        let [answer, decline] = layout::call_buttons();
        for (button, reply) in [(answer, Reply::Answer), (decline, Reply::Decline)] {
            let spot = m.spot_at((button.x + 5.0, button.y + 5.0)).unwrap();
            m.press(spot, 500.0);
            assert_eq!(m.reply.take(), Some(reply));
        }
        m.set_call(None);
        assert_ne!(m.view(), View::Call);
        assert!(m.call.is_some(), "still there to fade away");
    }
}
