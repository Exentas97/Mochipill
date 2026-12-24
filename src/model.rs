//! What the island knows, and which view it should show.
//!
//! Times are seconds on the app's own clock (see `system::now`).

use std::sync::Arc;

use crate::anim::POUR_LENGTH;

/// Ignore the pointer until it has rested this long, so crossing the island
/// on the way to a browser tab does not open it.
const HOVER_IN: f64 = 0.12;
const HOVER_OUT: f64 = 0.25;
const VOLUME_NOTICE: f64 = 1.6;
const POWER_NOTICE: f64 = 3.0;
const LOW_BATTERY: u8 = 20;
/// Changing tabs hides YouTube from us, so coming back to it soon is not news.
const YOUTUBE_REST: f64 = 60.0;
/// Spotify replaces its window while starting.
const SPOTIFY_REST: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Small pill with the time.
    Clock,
    /// Small pill with the current track.
    Media,
    Volume,
    Power,
    /// A service was just opened.
    Connected,
    /// Expanded, nothing playing.
    Dashboard,
    /// Expanded, with media controls.
    Player,
}

#[derive(Clone, Debug, Default)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    /// When `position` was measured.
    pub sampled_at: f64,
    pub can_seek: bool,
    pub art: Option<Arc<Art>>,
}

#[derive(Debug, PartialEq)]
pub struct Art {
    pub id: u64,
    /// The encoded image, as supplied by the player.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub plugged_in: bool,
}

impl Battery {
    pub fn is_low(&self) -> bool {
        !self.plugged_in && self.percent <= LOW_BATTERY
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// Both 0.0 to 1.0.
    pub cpu: f32,
    pub memory: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Spotify,
    YouTube,
}

impl Service {
    pub const ALL: [Self; 2] = [Self::Spotify, Self::YouTube];

    pub fn name(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify",
            Self::YouTube => "YouTube",
        }
    }

    /// How long it must have been closed before opening it is announced again.
    fn rest(self) -> f64 {
        match self {
            Self::Spotify => SPOTIFY_REST,
            Self::YouTube => YOUTUBE_REST,
        }
    }
}

#[derive(Default)]
pub struct Model {
    pub media: Option<Media>,
    pub volume: Option<Volume>,
    pub battery: Option<Battery>,
    pub stats: Stats,
    notice: Option<(View, f64)>,
    /// The service last announced, and when.
    connected: Option<(Service, f64)>,
    /// Since when each service has been closed, or `None` while it is open.
    /// Empty before the first look.
    closed: Option<[Option<f64>; 2]>,
    pointer_inside: bool,
    pointer_changed_at: f64,
    expanded: bool,
    held: bool,
}

impl Model {
    pub fn set_volume(&mut self, volume: Option<Volume>, now: f64) {
        // The first reading is just the current state, not a change.
        if let (Some(old), Some(new)) = (self.volume, volume) {
            if old.percent() != new.percent() || old.muted != new.muted {
                self.notice = Some((View::Volume, now + VOLUME_NOTICE));
            }
        }
        self.volume = volume;
    }

    pub fn set_battery(&mut self, battery: Option<Battery>, now: f64) {
        if let (Some(old), Some(new)) = (self.battery, battery) {
            if old.plugged_in != new.plugged_in || (new.is_low() && !old.is_low()) {
                self.notice = Some((View::Power, now + POWER_NOTICE));
            }
        }
        self.battery = battery;
    }

    /// Takes the services that are open now, and announces new ones.
    pub fn set_services(&mut self, open: &[Service], now: f64) {
        let Some(mut closed) = self.closed else {
            // Whatever is open at the first look was there before us.
            let state = |service| (!open.contains(&service)).then_some(f64::NEG_INFINITY);
            self.closed = Some(Service::ALL.map(state));
            return;
        };
        for (service, closed) in Service::ALL.into_iter().zip(&mut closed) {
            match *closed {
                Some(since) if open.contains(&service) => {
                    if now - since > service.rest() {
                        self.announce(service, now);
                    }
                    *closed = None;
                }
                None if !open.contains(&service) => *closed = Some(now),
                _ => {}
            }
        }
        self.closed = Some(closed);
    }

    pub fn announce(&mut self, service: Service, now: f64) {
        self.connected = Some((service, now));
        self.notice = Some((View::Connected, now + f64::from(POUR_LENGTH)));
    }

    /// The service being announced, and for how many seconds it has been.
    pub fn connected(&self, now: f64) -> Option<(Service, f32)> {
        self.connected
            .map(|(service, since)| (service, (now - since) as f32))
    }

    /// Keeps the island open wherever the pointer goes, while its menu is showing.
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

    /// A click opens the island without waiting for the hover delay.
    pub fn expand(&mut self) {
        self.expanded = true;
    }

    /// Applies hover delays and expires notices.
    pub fn tick(&mut self, now: f64) {
        let rested = now - self.pointer_changed_at;
        if self.pointer_inside && rested >= HOVER_IN {
            self.expanded = true;
        } else if !self.pointer_inside && rested >= HOVER_OUT {
            self.expanded = false;
        }
        if self.notice.is_some_and(|(_, until)| now >= until) {
            self.notice = None;
        }
    }

    pub fn is_playing(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.playing)
    }

    /// True while a delay is running, so the caller must keep ticking.
    pub fn waiting(&self) -> bool {
        self.notice.is_some() || self.pointer_inside != self.expanded
    }

    pub fn view(&self) -> View {
        match (self.expanded, &self.notice) {
            (true, _) if self.media.is_some() => View::Player,
            (true, _) => View::Dashboard,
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

/// Picks a readable accent from BGRA pixels: the average of the more colourful
/// ones, brightened so it stands out on black. `None` for greyscale images.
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
        let mut m = Model::default();
        m.set_services(&[Spotify], 0.0);
        assert_eq!(m.view(), View::Clock, "already open at the start");
        m.set_services(&[Spotify, YouTube], 1.0);
        assert_eq!(m.view(), View::Connected);
        assert_eq!(m.connected(1.5), Some((YouTube, 0.5)));
        m.tick(10.0);
        assert_eq!(m.view(), View::Clock, "it goes away by itself");
        m.set_services(&[Spotify], 11.0);
        m.set_services(&[Spotify, YouTube], 30.0);
        assert_eq!(m.view(), View::Clock, "only changed tabs");
        m.set_services(&[], 31.0);
        m.set_services(&[Spotify], 33.0);
        assert_eq!(m.view(), View::Clock, "only replaced its window");
        m.set_services(&[Spotify], 9000.0);
        assert_eq!(m.view(), View::Clock, "the computer was asleep");
        m.set_services(&[], 9001.0);
        m.set_services(&[Spotify], 9010.0);
        assert_eq!(m.connected(9010.0), Some((Spotify, 0.0)), "opened again");
        m.tick(9020.0);
        m.set_services(&[Spotify, YouTube], 9100.0);
        assert_eq!(m.view(), View::Connected, "back after a while");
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
        image.extend([0, 0, 200, 255].repeat(4)); // red, stored as BGRA
        let [r, g, b] = accent(&image).unwrap();
        assert!(r > 0.9 && g < 0.4 && b < 0.4);
    }
}
