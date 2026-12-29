use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use island::features::chime;
use island::features::sensors::Sensors;
use island::features::weather::{Forecast, Place};
use island::model::{Model, Stats, Update, View};
use island::platform::apps;
use island::platform::audio::{self, Audio};
use island::platform::calls::Calls;
use island::platform::downloads;
use island::platform::draw::Result;
use island::platform::inbox::{Inbox, PRIVACY};
use island::platform::media::{Command, MediaWatcher};
use island::platform::power;
use island::platform::system::{self, CpuMeter};
use island::platform::update::Updater;
use island::settings::Settings;
use island::ui::anim::{frame_time, Spring};
use island::ui::layout::{self, Control};
use island::ui::motion::Motion;
use island::ui::render::Renderer;

use crate::window::Window;

const INSTALL_TIMEOUT: f64 = 60.0;
const CLIPBOARD_TRIES: u32 = 10;
const JUST_SIGNED_IN: f64 = 180.0;
pub const IDLE_WAIT: u32 = 200;
const BARS_WAIT: u32 = 33;
// snow moves less than a pixel in this time
const SNOW_WAIT: u32 = 50;
const POINTER_WAIT: u32 = 50;

#[derive(Clone)]
pub enum Event {
    Refresh,
    PointerMoved,
    Press,
    Released,
    Click,
    Copied,
    CityChosen(Place),
    Locked,
    Scroll(f32),
    DisplayChanged,
}

// what the menu can do
#[derive(Clone)]
pub enum Action {
    Change(Settings),
    ChooseCity,
    UpdateLater,
    #[cfg(target_os = "windows")]
    Media(Command),
    #[cfg(target_os = "windows")]
    ForgetClips,
    Quit,
}

pub struct App {
    window: Window,
    renderer: Renderer,
    pub model: Model,
    media: MediaWatcher,
    audio: Audio,
    cpu: CpuMeter,
    updater: Updater,
    sensors: Sensors,
    forecast: Forecast,
    clipboard_tries: u32,
    downloads: Receiver<PathBuf>,
    inbox: Inbox,
    calls: Calls,
    update_seen: Option<[u32; 3]>,
    install_started: f64,
    motion: Motion,
    time: String,
    date: String,
    visible: bool,
    // 0 tucked away above the screen, 1 in place
    shown: Spring,
    quitting: bool,
    dirty: bool,
    last_frame: f64,
    next_slow_check: f64,
    next_clock: f64,
}

impl App {
    pub fn new(window: Window) -> Result<Self> {
        let wake = window.waker();
        let mut model = Model::default();
        model.battery = system::battery();
        model.settings = Settings::load();
        let new_here = system::seconds_since_sign_in().is_some_and(|s| s < JUST_SIGNED_IN);
        if new_here && model.settings.greeting {
            model.greet(system::hour_and_minute().0, system::now());
        }
        let forecast = Forecast::start(wake.clone());
        forecast.follow(model.settings.place.clone());
        let motion = Motion::new(View::Clock, model.room());
        Ok(Self {
            renderer: Renderer::new(window.dpi())?,
            window,
            model,
            media: MediaWatcher::start(wake.clone()),
            audio: audio::watch(wake.clone()),
            cpu: CpuMeter::default(),
            updater: Updater::start(wake.clone()),
            sensors: Sensors::start(wake.clone()),
            forecast,
            clipboard_tries: 0,
            downloads: downloads::watch(wake.clone()),
            inbox: Inbox::start(wake.clone()),
            calls: Calls::start(wake),
            update_seen: None,
            install_started: 0.0,
            motion,
            time: String::new(),
            date: String::new(),
            visible: false,
            shown: Spring::gentle(0.0),
            quitting: false,
            dirty: true,
            last_frame: system::now(),
            next_slow_check: 0.0,
            next_clock: 0.0,
        })
    }

    pub fn handle(&mut self, event: Event) -> Result<()> {
        self.dirty = true;
        let now = system::now();
        match event {
            Event::Refresh => {
                self.model.set_media(self.media.current(), now);
                self.model.set_volume(self.audio.volume(), now);
                self.model.stats.sensors = self.sensors.readings();
                self.model.set_weather(self.forecast.now());
                self.model.set_call(self.calls.ringing());
                if let Some(message) = self.inbox.newest() {
                    let blocked = message.app == PRIVACY;
                    let old = blocked && self.model.settings.told_blocked;
                    if self.model.settings.notifications && !old {
                        self.model.received(message, now);
                    }
                    if blocked && !old {
                        self.model.settings.told_blocked = true;
                        self.model.settings.save();
                    }
                }
                if let Some(file) = self.downloads.try_iter().last() {
                    self.model.downloaded(file, now);
                }
                let version = self.updater.version();
                if version != self.update_seen && self.model.update != Update::Installing {
                    self.update_seen = version;
                    self.model.update = Update::Ready;
                }
            }
            Event::PointerMoved if self.motion.dragging => self.drag(now),
            Event::PointerMoved => {}
            Event::Press => self.press(now),
            Event::Released => self.motion.dragging = false,
            Event::Click => self.click(now),
            Event::CityChosen(place) => {
                let mut settings = self.model.settings.clone();
                settings.place = Some(place);
                self.act(Action::Change(settings));
            }
            Event::Locked => {
                if self.model.settings.pause_when_locked && self.model.is_playing() {
                    self.media.send(Command::Pause);
                }
            }
            Event::Copied => self.clipboard_tries = CLIPBOARD_TRIES,
            Event::Scroll(steps) => self.scroll(steps, now),
            Event::DisplayChanged => {
                self.window.find_place()?;
                self.renderer = Renderer::new(self.window.dpi())?;
            }
        }
        Ok(())
    }

    fn scroll(&mut self, steps: f32, now: f64) {
        let over = |p| self.motion.pill().contains(p);
        if !self.window.pointer().is_some_and(over) {
            return;
        }
        if let Some(volume) = self.model.scroll_volume(steps, now) {
            self.audio.set_volume(volume);
        }
    }

    fn press(&mut self, now: f64) {
        let Some(point) = self.window.pointer() else {
            return;
        };
        let pill = layout::target(View::Volume, layout::USUAL);
        if self.motion.shows(View::Volume) && layout::over_volume_bar(pill, point) {
            self.motion.dragging = true;
            self.window.hold_pointer(true);
            self.drag(now);
        }
    }

    fn drag(&mut self, now: f64) {
        let Some((x, _)) = self.window.pointer() else {
            return;
        };
        let level = layout::volume_at(layout::target(View::Volume, layout::USUAL), x);
        if let Some(volume) = self.model.change_volume(level, now) {
            self.audio.set_volume(volume);
        }
    }

    fn click(&mut self, now: f64) {
        if std::mem::take(&mut self.motion.dragging) {
            self.window.hold_pointer(false);
            return;
        }
        let Some(point) = self.window.pointer() else {
            return;
        };
        // the glow catches clicks too
        if !self.motion.pill().contains(point) {
            return;
        }
        let pill = self.motion.pill();
        if self.motion.is_open() {
            let pages = self.model.pages();
            if let Some(i) = layout::tab_at(pill, pages.len(), point) {
                self.model.turn_to(pages[i]);
                return;
            }
        }
        if self.model.view() == View::Message {
            self.model.dismiss();
            if let Some(message) = self.model.message.clone() {
                std::thread::spawn(move || apps::show(&message.app, &message.title));
            }
            return;
        }
        if self.model.view() == View::Note {
            if let Some(file) = self.model.clickable().cloned() {
                std::thread::spawn(move || downloads::show_in_folder(&file));
                return;
            }
        }
        if let Some(spot) = self.model.spot_at(point) {
            self.model.press(spot, now);
            if let Some(text) = self.model.to_copy.take() {
                self.window.copy(&text);
            }
            if let Some(reply) = self.model.reply.take() {
                self.calls.reply(reply);
            }
            if let Some(wish) = self.model.wish.take() {
                std::thread::spawn(move || power::run(wish));
            }
            return;
        }
        if self.model.view() == View::Update {
            if self.model.update == Update::Ready {
                self.install_started = now;
                self.model.update = if self.updater.install() {
                    Update::Installing
                } else {
                    Update::None
                };
            }
            return;
        }
        if self.model.view() == View::Call {
            return;
        }
        if self.model.view() != View::Player {
            self.model.expand();
            return;
        }
        let Some(media) = self.model.media.as_mut() else {
            return;
        };
        let command = match layout::hit(layout::content(View::Player), point) {
            Some(Control::Previous) => Command::Previous,
            Some(Control::Next) => Command::Next,
            Some(Control::PlayPause) => {
                media.position = media.position_at(now);
                media.sampled_at = now;
                media.playing = !media.playing;
                Command::PlayPause
            }
            Some(Control::Cover) => {
                let (app, title) = (media.app.clone(), media.title.clone());
                std::thread::spawn(move || apps::show(&app, &title));
                return;
            }
            Some(Control::Seek(fraction)) if media.can_seek && media.duration > 0.0 => {
                media.position = f64::from(fraction) * media.duration;
                media.sampled_at = now;
                Command::Seek(media.position)
            }
            _ => return,
        };
        if matches!(command, Command::Previous | Command::Next) {
            self.model.skipping(now);
        }
        self.media.send(command);
    }

    pub fn act(&mut self, action: Action) {
        self.dirty = true;
        match action {
            Action::Quit => {
                self.quitting = true;
                self.next_slow_check = 0.0;
            }
            Action::UpdateLater => self.model.update = Update::None,
            #[cfg(target_os = "windows")]
            Action::Media(command) => {
                if matches!(command, Command::Previous | Command::Next) {
                    self.model.skipping(system::now());
                }
                self.media.send(command);
            }
            #[cfg(target_os = "windows")]
            Action::ForgetClips => self.model.forget_clips(),
            Action::ChooseCity => {
                self.window.ask_for_city();
            }
            Action::Change(settings) => {
                settings.save();
                if settings.place != self.model.settings.place {
                    self.forecast.follow(settings.place.clone());
                }
                self.model.settings = settings;
                if !self.model.settings.clipboard {
                    self.model.forget_clips();
                }
                self.next_clock = 0.0;
            }
        }
    }

    fn check_clock(&mut self, now: f64) {
        self.next_clock = now + system::next_second();
        let settings = &self.model.settings;
        let time = system::time_text(settings.hours, settings.seconds);
        if time != self.time {
            self.time = time;
            self.date = system::date_text();
            self.model.set_today(today(), now);
            let (hour, minute) = system::hour_and_minute();
            self.model.daylight = hour as f32 + minute as f32 / 60.0;
            let time = system::time_text(self.model.settings.hours, false);
            // not in the middle of a film
            if self.model.strike(hour, minute, &time, now) && self.visible {
                chime::play();
            }
            self.dirty = true;
        }
    }

    fn slow_checks(&mut self, now: f64) {
        self.next_slow_check = now + 1.0;
        let battery = system::battery();
        if battery != self.model.battery {
            self.model.set_battery(battery, now);
            self.dirty = true;
        }
        self.model.set_services(&apps::open_services(), now);
        let (memory, memory_size) = system::memory();
        let stats = Stats {
            cpu: self.cpu.sample().unwrap_or(0.0),
            memory,
            memory_size,
            sensors: self.sensors.readings(),
            uptime_minutes: system::uptime_minutes(),
            charge: battery.map(|b| f32::from(b.percent) / 100.0),
        };
        self.model.set_stats(stats, now);
        // the installer should have closed us by now
        if self.model.update == Update::Installing && now - self.install_started > INSTALL_TIMEOUT {
            self.model.update = Update::Ready;
        }
        let covered = self.window.is_covered();
        let gaming = covered && self.model.settings.game_bar && apps::is_playing_a_game();
        if gaming != self.model.gaming {
            self.model.gaming = gaming;
            self.window.let_clicks_through(gaming);
            self.dirty = true;
        }
        let visible = (!covered || gaming) && !self.quitting;
        if visible != self.visible {
            self.visible = visible;
            self.dirty = true;
            self.shown.target = if visible { 1.0 } else { 0.0 };
            if visible {
                self.window.show();
            }
        }
    }

    // how long to sleep, or none when it moves
    pub fn tick(&mut self) -> Result<Option<u32>> {
        let now = system::now();
        let was_moving = self.motion.moving() || !self.shown.settled();
        let dt = frame_time((now - self.last_frame) as f32, was_moving);
        self.last_frame = now;
        if now >= self.next_clock {
            self.check_clock(now);
        }
        // another program can still have it open
        if self.clipboard_tries > 0 && self.model.settings.clipboard {
            self.clipboard_tries -= 1;
            if let Ok(text) = self.window.copied() {
                self.clipboard_tries = 0;
                self.model.copied(text);
                self.dirty = true;
            }
        }
        if now >= self.next_slow_check {
            self.slow_checks(now);
        }

        let reachable = self.visible && !self.model.gaming;
        let pointer = self.window.pointer().filter(|_| reachable);
        let over = pointer.is_some_and(|p| self.motion.pill().contains(p));
        self.model.set_pointer(over || self.motion.dragging, now);
        self.model.tick(now);

        self.model.set_locks(system::locks(), now);
        let note = self.model.note();
        self.model.note_width = note.map(|n| self.renderer.note_width(n));
        let view = self.model.view();
        self.motion.aim(view, self.model.room());
        let looking = self.motion.is_open() || self.model.gaming;
        self.sensors.look(looking && self.visible);
        self.inbox.listen(self.model.settings.notifications);
        self.calls.listen(self.model.settings.calls);
        self.motion.follow(&self.model, now, pointer);
        self.motion.step(dt);
        let busy = self.motion.scene_moves()
            || view == View::Connected
            || self.model.update == Update::Installing;
        let sliding = !self.shown.settled();
        self.shown.step(dt);
        let moving = busy || sliding || self.motion.moving();
        let on_screen = self.visible || sliding;

        let bars =
            matches!(view, View::Media | View::Song | View::Player) && self.model.is_playing();
        if std::mem::take(&mut self.model.ring) {
            self.window.beep();
        }
        let timing = self.model.timer.is_running();
        let picture = view == View::Dashboard && self.model.winter_picture();
        let snow = (self.model.frosty() && layout::is_small(view) && !self.model.gaming) || picture;
        let colours = self.model.settings.moving_edge;
        let live = colours
            || timing
            || moving
            || bars
            || snow
            || self.model.pointer_inside()
            || self.model.waiting();
        if on_screen && (live || self.dirty) {
            self.present(pointer, now)?;
            self.motion.title_overflow = self.renderer.title_overflow();
            self.dirty = self.renderer.fading(now);
        }
        if sliding && !self.visible && self.shown.settled() {
            self.window.hide();
            if self.quitting {
                self.window.quit();
            }
        }
        let next_clock = ((self.next_clock - now).max(0.0) * 1000.0) as u32 + 1;
        Ok(match () {
            () if !on_screen => Some(IDLE_WAIT),
            () if moving || self.dirty => None,
            () if bars || colours => Some(BARS_WAIT),
            () if snow => Some(SNOW_WAIT),
            () if timing && !self.model.pointer_inside() => Some(IDLE_WAIT),
            () if live => Some(POINTER_WAIT),
            () => Some(IDLE_WAIT.min(next_clock)),
        })
    }

    // where the window hears the mouse. windows knows where it is anywhere, but
    // linux only over this, so the snow on top of the pill has to be part of it
    fn felt(&self) -> layout::Rect {
        let pill = self.motion.pill();
        let snow =
            cfg!(target_os = "linux") && self.model.frosty() && layout::is_small(self.model.view());
        let up = if snow { pill.y.max(0.0) } else { 0.0 };
        layout::Rect::new(pill.x, pill.y - up, pill.w, pill.h + up)
    }

    fn present(&mut self, pointer: Option<(f32, f32)>, now: f64) -> Result<()> {
        let level = self.audio.peak();
        self.renderer.draw(&self.motion.frame(
            &self.model,
            now,
            level,
            &self.time,
            &self.date,
            pointer,
        ))?;
        let hidden = (1.0 - self.shown.value) * self.motion.pill().h;
        let seen = self.shown.value.clamp(0.0, 1.0);
        self.window
            .present(self.renderer.canvas(), self.felt(), hidden, seen)
    }
}

// MOCHIPILL_DATE=2027-01-01 shows that day's decorations, in test builds only
fn today() -> island::features::calendar::Day {
    let asked = std::env::var("MOCHIPILL_DATE").ok();
    let asked = asked.filter(|_| cfg!(debug_assertions));
    let parts: Vec<i32> = asked
        .iter()
        .flat_map(|date| date.split('-'))
        .filter_map(|part| part.parse().ok())
        .collect();
    match parts[..] {
        [year, month, day] => island::features::calendar::Day { year, month, day },
        _ => system::today(),
    }
}
