use crate::model::{Drive, Model, Stats, Update, View, GAUGES};
use crate::season::Season;
use crate::settings::Theme;
use crate::ui::anim::{ease, RectSpring, Spring};
use crate::ui::dots::Dots;
use crate::ui::layout::{self, is_small, Control, Rect, Room};
use crate::ui::render::Frame;
use crate::ui::scene::Scene;

const OPEN: f32 = 0.5;
const CLOSE: f32 = 0.32;
// how far open before the first part of the big view arrives
pub const CLEARED: f32 = 0.1;
pub const UPDATE: usize = 4;
pub const VOLUME: usize = 5;
pub const TABS: usize = 7;
// then whatever the open page has
pub const PAGE: usize = TABS + 6;
pub const HOVERS: usize = PAGE + 12;

// scrolls to the end, rests, comes back and starts over
fn there_and_back(t: f64, distance: f32) -> f32 {
    const REST: f32 = 1.4;
    const SPEED: f32 = 34.0;
    if distance <= 0.0 {
        return 0.0;
    }
    let (there, back) = (distance / SPEED + 0.6, distance / SPEED / 2.0 + 0.6);
    let t = (t % f64::from(there + back + REST * 2.0)) as f32;
    distance * (ease((t - REST) / there) - ease((t - REST * 2.0 - there) / back))
}

// a drive as the page shows it now
pub struct Shown {
    pub drive: Drive,
    // in percent
    pub used: Spring,
}

pub struct Motion {
    view: View,
    from: View,
    to: View,
    big: View,
    open: f32,
    top: Spring,
    width: Spring,
    height: Spring,
    opacity: Spring,
    leaving: Spring,
    cover: RectSpring,
    bars: RectSpring,
    art_opacity: Spring,
    paused: Spring,
    volume: Spring,
    volume_seen: Spring,
    // in percent, and how visible each of them is
    stats: [Spring; GAUGES],
    known: [Spring; GAUGES],
    dots: [Dots; 3],
    drives: Vec<Shown>,
    drives_seen: Spring,
    drives_page: Spring,
    // how far the song bar still is from the real position
    behind: Spring,
    muted: Spring,
    installing: Spring,
    // previous, play, next, seek, update, volume, cover, then the tabs
    hover: [Spring; HOVERS],
    strip: Spring,
    tab: Spring,
    month: Spring,
    timer_set: Spring,
    ticking: Spring,
    asking: Spring,
    weather: Spring,
    quote: Spring,
    glass: Spring,
    colours: Spring,
    scene: Option<Scene>,
    scene_seen: Spring,
    winter: Spring,
    season: Option<Season>,
    // something moves at the bottom of the home page
    event: bool,
    corner: Spring,
    corner_size: Spring,
    // the tick glides between rows, and they make way for a new one
    clip: Spring,
    clip_seen: Spring,
    clips_moved: Spring,
    clips_gone: Spring,
    clips_added: usize,
    // what the timer bar still has to catch up with
    timer_behind: Spring,
    timer: f32,
    last_big: View,
    swapped: Spring,
    played: f32,
    // how much of the player title does not fit
    pub title_overflow: f32,
    title: String,
    title_since: f64,
    title_scroll: Spring,
    pub dragging: bool,
    moving: bool,
}

impl Motion {
    pub fn new(view: View, room: Room) -> Self {
        let (w, h) = layout::size(view, room);
        let art = layout::cover(view).zip(layout::bars(view));
        let (cover, bars) = art.unwrap_or_else(|| layout::tucked_in(view, room));
        Self {
            view,
            from: view,
            to: view,
            big: view,
            open: if is_small(view) { 0.0 } else { 1.0 },
            top: Spring::fluid(layout::top(view)),
            width: Spring::fluid(w),
            height: Spring::fluid(h),
            opacity: Spring::smooth(1.0),
            leaving: Spring::gentle(1.0),
            cover: RectSpring::new(cover),
            bars: RectSpring::new(bars),
            art_opacity: Spring::quick(if art.is_some() { 1.0 } else { 0.0 }),
            paused: Spring::smooth(0.0),
            volume: Spring::smooth(0.0),
            volume_seen: Spring::smooth(0.0),
            stats: [Spring::gentle(0.0); GAUGES],
            known: [Spring::smooth(1.0); GAUGES],
            dots: Default::default(),
            drives: Vec::new(),
            drives_seen: Spring::smooth(1.0),
            drives_page: Spring::fluid(0.0),
            behind: Spring::gentle(0.0),
            muted: Spring::smooth(0.0),
            installing: Spring::smooth(0.0),
            hover: [Spring::smooth(0.0); HOVERS],
            strip: Spring::smooth(if is_small(view) { 0.0 } else { 1.0 }),
            tab: Spring::fluid(0.0),
            month: Spring::fluid(0.0),
            timer_set: Spring::smooth(0.0),
            ticking: Spring::smooth(0.0),
            asking: Spring::smooth(0.0),
            weather: Spring::smooth(0.0),
            quote: Spring::smooth(1.0),
            glass: Spring::gentle(0.0),
            colours: Spring::gentle(0.0),
            scene: None,
            scene_seen: Spring::gentle(0.0),
            winter: Spring::smooth(0.0),
            season: None,
            event: false,
            corner: Spring::gentle(0.0),
            corner_size: Spring::gentle(1.0),
            clip: Spring::fluid(0.0),
            clip_seen: Spring::smooth(0.0),
            clips_moved: Spring::fluid(0.0),
            clips_gone: Spring::smooth(0.0),
            clips_added: 0,
            timer_behind: Spring::gentle(0.0),
            timer: 0.0,
            last_big: view,
            swapped: Spring::smooth(1.0),
            played: 0.0,
            title_overflow: 0.0,
            title: String::new(),
            title_since: 0.0,
            title_scroll: Spring::gentle(0.0),
            dragging: false,
            moving: false,
        }
    }

    pub fn is_open(&self) -> bool {
        !is_small(self.view)
    }

    // in place, not still rolling in
    pub fn shows(&self, view: View) -> bool {
        self.view == view && self.leaving.value > 0.8
    }

    pub fn moving(&self) -> bool {
        self.moving
    }

    pub fn pill(&self) -> Rect {
        layout::pill(self.top.value, self.width.value, self.height.value)
    }

    pub fn aim(&mut self, view: View, room: Room) {
        if view != self.view {
            self.change(view, room);
        }
        (self.width.target, self.height.target) = layout::size(view, room);
        self.top.target = layout::top(view);
    }

    pub fn follow(&mut self, model: &Model, now: f64, pointer: Option<(f32, f32)>) {
        let on = |yes| if yes { 1.0 } else { 0.0 };
        self.muted.target = on(model.volume.is_some_and(|v| v.muted));
        self.installing.target = on(model.update == Update::Installing);
        self.set_hover(model, pointer);
        self.scroll_title(model, now);
        self.set_paused(!model.is_playing());
        let level = model.volume.map_or(0.0, |v| v.level);
        self.set_volume(level, model.volume_changed());
        self.set_stats(&model.stats);
        self.set_drives(model);
        self.set_tab(model);
        self.set_timer(model, now);
        self.set_clips(model);
        self.glass.target = on(model.settings.theme == Theme::Glass);
        self.set_scene(model.scene());
        self.winter.target = on(self.view == View::Dashboard && model.winter_picture());
        self.colours.target = on(model.settings.moving_edge);
        self.event = model.event().is_some();
        let season = model.season();
        // one is gone before the next comes in
        if season.is_some() && self.corner.value < 0.01 {
            self.season = season;
        }
        let season = season.filter(|_| season == self.season);
        let room = self.view == View::Clock || !is_small(self.view);
        self.corner.target = on(room && season.is_some());
        // out of the way of buttons and the battery
        self.corner_size.target = match self.view {
            View::Clock if model.battery.is_none() => 1.0,
            View::Dashboard => 0.72,
            _ => 0.6,
        };
        self.weather.target = on(model.has_weather());
        self.quote.target = on(model.settings.quote);
        if self.open == 0.0 {
            self.weather.value = self.weather.target;
        }
        self.month.target = model.month as f32;
        if self.open == 0.0 {
            self.month.value = self.month.target;
        }
        let played = model.media.as_ref().map_or(0.0, |m| m.progress_at(now));
        self.set_played(played * 100.0);
    }

    fn set_hover(&mut self, model: &Model, pointer: Option<(f32, f32)>) {
        let tab = pointer
            .filter(|_| !is_small(self.view))
            .and_then(|point| layout::tab_at(self.pill(), model.pages().len(), point))
            .map(|i| TABS + i);
        let over = pointer.and_then(|point| match self.view {
            View::Player if self.open == 1.0 => {
                let control = layout::hit(layout::content(View::Player), point)?;
                let can_seek = model.media.as_ref().is_some_and(|m| m.can_seek);
                (can_seek || !matches!(control, Control::Seek(_))).then(|| control.slot())
            }
            View::Update if model.update == Update::Ready => {
                self.pill().contains(point).then_some(UPDATE)
            }
            View::Volume => {
                let pill = layout::target(View::Volume, layout::USUAL);
                (self.dragging || layout::over_volume_bar(pill, point)).then_some(VOLUME)
            }
            _ => model.spot_at(point).map(|spot| PAGE + spot),
        });
        for (i, spring) in self.hover.iter_mut().enumerate() {
            spring.target = if over.or(tab) == Some(i) { 1.0 } else { 0.0 };
        }
    }

    fn scroll_title(&mut self, model: &Model, now: f64) {
        let title = model.media.as_ref().map_or("", |m| &m.title);
        if self.open < 1.0 || self.view != View::Player || title != self.title {
            title.clone_into(&mut self.title);
            self.title_since = now;
        }
        self.title_scroll.target = there_and_back(now - self.title_since, self.title_overflow);
    }

    // one fades out before the next comes in
    fn set_scene(&mut self, scene: Option<Scene>) {
        if self.scene != scene && self.scene_seen.value < 0.01 {
            self.scene = scene;
        }
        let same = self.scene == scene && scene.is_some();
        self.scene_seen.target = if same { 1.0 } else { 0.0 };
    }

    pub fn scene_moves(&self) -> bool {
        let page = self.view == View::Dashboard;
        let falls = page && self.scene.is_some() && self.scene_seen.value > 0.0;
        // the moon is still
        let glitters = self.season != Some(Season::Eid) && self.corner.value > 0.01;
        falls || (page && self.event) || (self.is_open() && glitters)
    }

    fn set_clips(&mut self, model: &Model) {
        let added = model.clips_added - self.clips_added;
        self.clips_added = model.clips_added;
        let shown = self.view == View::Clipboard;
        self.clips_gone.target = if model.clips.is_empty() { 1.0 } else { 0.0 };
        if shown {
            self.clips_moved.value -= added.min(1) as f32;
        } else {
            self.clips_gone.value = self.clips_gone.target;
        }
        self.clip_seen.target = if model.clip.is_some() { 1.0 } else { 0.0 };
        if let Some(clip) = model.clip {
            self.clip.target = clip as f32;
            if !shown || self.clip_seen.value < 0.01 {
                self.clip.value = self.clip.target;
            }
        }
    }

    fn set_timer(&mut self, model: &Model, now: f64) {
        let on = |yes| if yes { 1.0 } else { 0.0 };
        self.timer_set.target = on(model.timer.is_set());
        self.ticking.target = on(model.timer.is_running());
        self.asking.target = on(model.asks_restart);
        let share = model.timer.share(now) * 100.0;
        let jump = self.timer - share;
        self.timer = share;
        if jump.abs() > 2.0 {
            self.timer_behind.value += jump;
        }
    }

    fn set_tab(&mut self, model: &Model) {
        self.strip.target = if is_small(self.view) { 0.0 } else { 1.0 };
        let pages = model.pages();
        if let Some(index) = pages.iter().position(|p| *p == self.view) {
            self.tab.target = layout::tab_offset(index, pages.len());
            if self.strip.value < 0.01 {
                self.tab.value = self.tab.target;
            }
        }
    }

    fn set_stats(&mut self, stats: &Stats) {
        let hidden = self.open == 0.0 && self.view != View::Game;
        let both = self.stats.iter_mut().zip(&mut self.known);
        for ((spring, known), value) in both.zip(stats.gauges()) {
            known.target = if value.is_some() { 1.0 } else { 0.0 };
            // what is lost keeps its last number while it fades away
            if let Some(value) = value {
                spring.target = value * 100.0;
                if hidden || known.value < 0.01 {
                    spring.value = spring.target;
                }
            }
            if hidden {
                known.value = known.target;
            }
        }
        let shares = [stats.cpu, stats.sensors.gpu.unwrap_or(0.0), stats.memory];
        for (dots, share) in self.dots.iter_mut().zip(shares) {
            dots.show(share);
            if hidden {
                dots.jump();
            }
        }
    }

    // when one is plugged in or out, the old list fades before the new one comes
    fn set_drives(&mut self, model: &Model) {
        let new = &model.stats.sensors.drives;
        let hidden = self.open == 0.0;
        let names = self.drives.iter().map(|shown| &shown.drive.name);
        let mut same = names.eq(new.iter().map(|drive| &drive.name));
        if !same && (hidden || self.drives.is_empty() || self.drives_seen.value < 0.01) {
            if self.drives.is_empty() {
                self.drives_seen.value = 0.0;
            }
            let shown = |drive: &Drive| Shown {
                drive: drive.clone(),
                used: Spring::gentle(drive.used * 100.0),
            };
            self.drives = new.iter().map(shown).collect();
            same = true;
        }
        if same {
            for (shown, drive) in self.drives.iter_mut().zip(new) {
                shown.used.target = drive.used * 100.0;
                if shown.drive != *drive {
                    shown.drive = drive.clone();
                }
            }
            self.drives_page.target = model.drives_page() as f32;
        }
        self.drives_seen.target = if same { 1.0 } else { 0.0 };
        if hidden {
            self.drives_seen.value = self.drives_seen.target;
            self.drives_page.value = self.drives_page.target;
        }
    }

    fn set_played(&mut self, played: f32) {
        let jump = self.played - played;
        self.played = played;
        if self.open == 0.0 && !matches!(self.view, View::Media | View::Song) {
            self.behind.value = 0.0;
        } else if jump.abs() > 1.0 {
            self.behind.value += jump;
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused.target = if paused { 1.0 } else { 0.0 };
    }

    pub fn set_volume(&mut self, level: f32, seen: bool) {
        self.volume.target = level;
        self.volume_seen.target = if seen { 1.0 } else { 0.0 };
    }

    fn change(&mut self, view: View, room: Room) {
        let was = std::mem::replace(&mut self.view, view);
        if layout::rolls(was, view) {
            (self.from, self.to) = (was, view);
            self.leaving.value = 0.0;
            self.opacity.value = 1.0;
        } else if is_small(view) {
            (self.from, self.to) = (was, view);
            self.leaving = Spring::gentle(1.0);
            if is_small(was) && !layout::grows(was, view) {
                self.opacity.value = 0.0;
            }
        }
        if !is_small(view) {
            if was == View::Connected {
                self.open = 1.0;
            } else if self.open > 0.0 && self.big != view {
                self.open = CLEARED;
                self.last_big = self.big;
                self.swapped.value = 0.0;
                self.opacity.value = 0.0;
            }
            self.big = view;
        }
        self.place_artwork(was, view, room);
    }

    fn place_artwork(&mut self, was: View, view: View, room: Room) {
        let Some((cover, bars)) = layout::cover(view).zip(layout::bars(view)) else {
            self.art_opacity.target = 0.0;
            if !is_small(was) && is_small(view) {
                let (cover, bars) = layout::tucked_in(view, room);
                self.cover.aim(cover);
                self.bars.aim(bars);
            }
            return;
        };
        if self.art_opacity.target == 0.0 {
            self.art_opacity.target = 1.0;
            if self.art_opacity.value < 0.01 {
                let grows = is_small(was) && was != View::Connected && !is_small(view);
                let (cover, bars) = if grows {
                    layout::tucked_in(was, room)
                } else {
                    (cover, bars)
                };
                self.cover = RectSpring::new(cover);
                self.bars = RectSpring::new(bars);
            }
        }
        self.cover.aim(cover);
        self.bars.aim(bars);
    }

    pub fn step(&mut self, dt: f32) {
        self.moving = !self.cover.settled() || !self.bars.settled();
        self.cover.step(dt);
        self.bars.step(dt);
        for spring in [
            &mut self.top,
            &mut self.width,
            &mut self.height,
            &mut self.opacity,
            &mut self.leaving,
            &mut self.art_opacity,
            &mut self.paused,
            &mut self.volume,
            &mut self.volume_seen,
            &mut self.behind,
            &mut self.muted,
            &mut self.installing,
            &mut self.swapped,
            &mut self.title_scroll,
            &mut self.strip,
            &mut self.tab,
            &mut self.month,
            &mut self.timer_set,
            &mut self.ticking,
            &mut self.asking,
            &mut self.weather,
            &mut self.quote,
            &mut self.glass,
            &mut self.colours,
            &mut self.scene_seen,
            &mut self.winter,
            &mut self.corner,
            &mut self.corner_size,
            &mut self.clip,
            &mut self.clip_seen,
            &mut self.clips_moved,
            &mut self.clips_gone,
            &mut self.timer_behind,
            &mut self.drives_seen,
            &mut self.drives_page,
        ]
        .into_iter()
        .chain(&mut self.stats)
        .chain(&mut self.known)
        .chain(self.drives.iter_mut().map(|shown| &mut shown.used))
        .chain(&mut self.hover)
        {
            self.moving |= !spring.settled();
            spring.step(dt);
        }
        for dots in &mut self.dots {
            self.moving |= dots.step(dt.min(0.1));
        }
        let was = self.open;
        self.open = if is_small(self.view) {
            // not quite closed while the pill is still shrinking
            let shrinking = self.width.value - self.width.target > 1.0;
            let least = if shrinking && was > 0.0 { 0.001 } else { 0.0 };
            (was - dt.min(0.1) / CLOSE).max(least)
        } else {
            (was + dt.min(0.1) / OPEN).min(1.0)
        };
        self.moving |= self.open != was;
    }

    pub fn frame<'a>(
        &'a self,
        model: &'a Model,
        now: f64,
        level: f32,
        time: &'a str,
        date: &'a str,
        pointer: Option<(f32, f32)>,
    ) -> Frame<'a> {
        Frame {
            model,
            view: self.view,
            from: self.from,
            to: self.to,
            big: self.big,
            open: self.open,
            top: self.top.value,
            width: self.width.value,
            height: self.height.value,
            opacity: self.opacity.value,
            leaving: self.leaving.value,
            cover: self.cover.rect(),
            bars: self.bars.rect(),
            art_opacity: self.art_opacity.value,
            paused: self.paused.value,
            volume: self.volume.value,
            volume_seen: self.volume_seen.value,
            stats: self.stats.map(|s| s.value / 100.0),
            known: self.known.map(|s| s.value.clamp(0.0, 1.0)),
            dots: &self.dots,
            drives: &self.drives,
            drives_seen: self.drives_seen.value.clamp(0.0, 1.0),
            drives_page: self.drives_page.value,
            behind: self.behind.value / 100.0,
            muted: self.muted.value,
            installing: self.installing.value,
            hover: self.hover.map(|s| s.value),
            strip: self.strip.value,
            tab: self.tab.value,
            month: self.month.value,
            timer: ((self.timer + self.timer_behind.value) / 100.0).clamp(0.0, 1.0),
            timer_set: self.timer_set.value,
            ticking: self.ticking.value,
            asking: self.asking.value,
            weather: self.weather.value,
            quote: self.quote.value.clamp(0.0, 1.0),
            glass: self.glass.value.clamp(0.0, 1.0),
            colours: self.colours.value.clamp(0.0, 1.0),
            scene: self.scene,
            scene_seen: self.scene_seen.value,
            winter: self.winter.value.clamp(0.0, 1.0),
            season: self.season,
            corner: self.corner.value.clamp(0.0, 1.0),
            corner_size: self.corner_size.value,
            clip: self.clip.value,
            clip_seen: self.clip_seen.value,
            clips_moved: self.clips_moved.value,
            clips_gone: self.clips_gone.value,
            last_big: self.last_big,
            swapped: self.swapped.value,
            title_scroll: self.title_scroll.value,
            now,
            level,
            time,
            date,
            pointer,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Gauge;

    const FRAME: f32 = 1.0 / 60.0;

    fn run(m: &mut Motion, view: View, frames: usize) {
        for _ in 0..frames {
            m.aim(view, layout::USUAL);
            m.step(FRAME);
        }
    }

    fn frames_to_rest(m: &mut Motion, view: View) -> usize {
        for i in 0..240 {
            run(m, view, 1);
            if !m.moving() {
                return i;
            }
        }
        panic!("never settles on {view:?}");
    }

    #[test]
    fn cover_grows_out_of_the_clock_and_goes_back() {
        let mut m = Motion::new(View::Clock, layout::USUAL);
        run(&mut m, View::Player, 1);
        let start = m.cover.rect();
        assert!(start.w < 25.0 && start.x > 140.0, "{start:?}");
        frames_to_rest(&mut m, View::Player);
        assert_eq!(Some(m.cover.rect()), layout::cover(View::Player));
        assert_eq!(m.open, 1.0);
        frames_to_rest(&mut m, View::Clock);
        assert_eq!(
            m.cover.rect(),
            layout::tucked_in(View::Clock, layout::USUAL).0
        );
        assert_eq!((m.open, m.art_opacity.value), (0.0, 0.0));
    }

    #[test]
    fn turning_back_half_way_does_not_jump() {
        for (small, big) in [
            (View::Clock, View::Player),
            (View::Media, View::Player),
            (View::Clock, View::Dashboard),
        ] {
            let mut m = Motion::new(small, layout::USUAL);
            for view in [big, small, big, small] {
                let (open, cover, width) = (m.open, m.cover.rect(), m.width.value);
                m.aim(view, layout::USUAL);
                m.step(FRAME);
                assert!((m.open - open).abs() < 0.06, "{small:?} {view:?}");
                assert!(
                    (m.cover.rect().x - cover.x).abs() < 12.0,
                    "{small:?} {view:?}"
                );
                assert!((m.width.value - width).abs() < 30.0);
                assert_eq!(m.opacity.value, 1.0);
                run(&mut m, view, 8);
            }
        }
    }

    #[test]
    fn text_is_handed_back_only_when_the_pill_is_small_again() {
        let mut m = Motion::new(View::Player, layout::USUAL);
        while m.open > 0.0 {
            run(&mut m, View::Media, 1);
        }
        assert!(m.width.value - layout::size(View::Media, layout::USUAL).0 <= 1.0);
    }

    #[test]
    fn everything_settles() {
        use View::*;
        let views = [
            Clock, Media, Player, Clock, Player, Media, Dashboard, Player, Dashboard, Clock,
            Connected, Player, Volume, Connected, Clock, Dashboard, Connected, Media, Update,
            Clock,
        ];
        let mut m = Motion::new(Clock, layout::USUAL);
        for view in views {
            run(&mut m, view, 5);
        }
        for view in views {
            frames_to_rest(&mut m, view);
            assert_eq!(m.open, if is_small(view) { 0.0 } else { 1.0 });
            assert_eq!((m.opacity.value, m.leaving.value), (1.0, 1.0), "{view:?}");
        }
    }

    #[test]
    fn numbers_glide_to_new_readings() {
        let mut model = Model::default();
        let mut m = Motion::new(View::Dashboard, layout::USUAL);
        let cpu = |m: &Motion| m.stats[0].value;
        model.stats.cpu = 0.5;
        m.follow(&model, 0.0, None);
        m.step(1.0 / 60.0);
        assert!(cpu(&m) > 0.0 && cpu(&m) < 10.0, "no jump: {}", cpu(&m));
        for _ in 0..60 {
            m.step(1.0 / 60.0);
        }
        assert_eq!(cpu(&m), 50.0);
        assert!(!m.moving());
    }

    #[test]
    fn a_lost_reading_fades_with_its_last_number() {
        let mut model = Model::default();
        let mut m = Motion::new(View::System, layout::USUAL);
        let heat = Gauge::CpuHeat as usize;
        let mut run = |degrees| {
            model.stats.sensors.heat.processor = degrees;
            let before = m.known[heat].value;
            m.follow(&model, 0.0, None);
            m.step(FRAME);
            assert!((m.known[heat].value - before).abs() < 0.2);
            for _ in 0..90 {
                m.follow(&model, 0.0, None);
                m.step(FRAME);
            }
            (m.known[heat].value, m.stats[heat].value.round())
        };
        run(None);
        assert_eq!(run(Some(51.0)), (1.0, 51.0));
        assert_eq!(run(None), (0.0, 51.0));
        assert_eq!(run(Some(40.0)), (1.0, 40.0));
    }

    #[test]
    fn drives_come_and_go_without_a_jump() {
        let mut model = Model::default();
        let mut m = Motion::new(View::System, layout::USUAL);
        for count in [0, 2, 3, 14, 1] {
            let drive = |i: u64| Drive::new(format!("{i}"), i, 20).unwrap();
            model.stats.sensors.drives = (0..count).map(drive).collect();
            for _ in 0..120 {
                let (was, seen) = (m.drives.len(), m.drives_seen.value);
                m.follow(&model, 0.0, None);
                assert!(m.drives.len() == was || m.drives_seen.value < 0.01);
                m.step(FRAME);
                assert!(was == 0 || (m.drives_seen.value - seen).abs() < 0.2);
            }
            assert_eq!((m.drives.len() as u64, m.drives_seen.value), (count, 1.0));
            assert!(!m.moving());
        }
    }

    #[test]
    fn seeking_glides_and_playing_does_not_lag() {
        let mut m = Motion::new(View::Player, layout::USUAL);
        m.set_played(10.0);
        for _ in 0..90 {
            m.step(1.0 / 60.0);
        }
        m.set_played(10.02);
        assert_eq!(m.behind.value, 0.0);
        m.set_played(80.0);
        assert!((m.played + m.behind.value - 10.02).abs() < 0.01);
        for _ in 0..90 {
            m.step(1.0 / 60.0);
        }
        assert_eq!(m.behind.value, 0.0);
    }

    #[test]
    fn dashboard_gives_way_to_the_player_without_a_jump() {
        let mut m = Motion::new(View::Dashboard, layout::USUAL);
        m.aim(View::Player, layout::USUAL);
        assert_eq!((m.last_big, m.big), (View::Dashboard, View::Player));
        assert_eq!(m.swapped.value, 0.0);
        for _ in 0..90 {
            m.step(1.0 / 60.0);
        }
        assert_eq!(m.swapped.value, 1.0);
    }

    #[test]
    fn hover_fades_in_and_out() {
        let mut model = Model::default();
        model.set_media(Some(Default::default()), 0.0);
        let mut m = Motion::new(View::Player, layout::USUAL);
        let (_, play) = layout::buttons(layout::content(View::Player))[1];
        let middle = Some((play.center_x(), play.y + play.h / 2.0));
        m.follow(&model, 0.0, middle);
        m.step(1.0 / 60.0);
        let play = |m: &Motion| m.hover[Control::PlayPause.slot()].value;
        assert!(play(&m) > 0.0 && play(&m) < 0.5);
        m.follow(&model, 0.0, None);
        for _ in 0..60 {
            m.step(1.0 / 60.0);
        }
        assert_eq!(play(&m), 0.0);
    }

    #[test]
    fn a_new_song_grows_the_pill_without_blinking() {
        let mut m = Motion::new(View::Media, layout::USUAL);
        m.aim(View::Song, layout::USUAL);
        assert_eq!((m.opacity.value, m.leaving.value), (1.0, 1.0));
        let before = m.cover.rect();
        m.step(1.0 / 60.0);
        assert!((m.cover.rect().w - before.w).abs() < 4.0);
        assert_eq!(m.art_opacity.value, 1.0);
    }

    #[test]
    fn long_titles_scroll_to_the_end_and_back() {
        assert_eq!(there_and_back(100.0, 0.0), 0.0);
        let at = |t: f64| there_and_back(t, 100.0);
        assert_eq!(at(1.0), 0.0, "time to read the start");
        let places: Vec<_> = (0..1200).map(|i| at(f64::from(i) / 60.0)).collect();
        assert!(places.iter().any(|&x| x > 99.9));
        assert!(
            places.windows(2).all(|p| (p[1] - p[0]).abs() < 2.5),
            "no jump"
        );
    }

    #[test]
    fn timer_bar_glides_when_minutes_are_added() {
        let mut model = Model::default();
        let mut m = Motion::new(View::Tools, layout::USUAL);
        model.timer.add(60.0, 0.0);
        m.follow(&model, 0.0, None);
        let shown = |m: &Motion| m.timer + m.timer_behind.value;
        assert!(shown(&m).abs() < 0.01, "starts from empty");
        for _ in 0..200 {
            m.step(1.0 / 60.0);
        }
        assert!((shown(&m) - 100.0).abs() < 0.5);
        m.follow(&model, 1.0, None);
        assert!(!m.moving(), "counting down needs no spring");
    }

    #[test]
    fn scenes_fade_into_each_other() {
        let mut m = Motion::new(View::Dashboard, layout::USUAL);
        let mut seen = 0.0;
        for scene in [Some(Scene::Rain), Some(Scene::Snow), None] {
            for _ in 0..240 {
                let was = m.scene;
                m.set_scene(scene);
                assert!(m.scene == was || m.scene_seen.value < 0.01);
                m.step(1.0 / 60.0);
                assert!((m.scene_seen.value - seen).abs() < 0.2);
                seen = m.scene_seen.value;
            }
            assert_eq!(m.scene, scene);
        }
        assert!(!m.scene_moves());
    }

    #[test]
    fn the_corner_makes_way_without_jumping() {
        let mut model = Model::default();
        model.today = crate::features::calendar::Day {
            year: 2026,
            month: 12,
            day: 25,
        };
        let mut m = Motion::new(View::Clock, model.room());
        let mut old = (0.0, 1.0);
        for (view, seen, size) in [
            (View::Clock, 1.0, 1.0),
            (View::Dashboard, 1.0, 0.72),
            (View::Calendar, 1.0, 0.6),
            (View::Media, 0.0, 0.6),
            (View::Clock, 1.0, 1.0),
        ] {
            m.aim(view, model.room());
            for _ in 0..240 {
                m.follow(&model, 0.0, None);
                m.step(1.0 / 60.0);
                let new = (m.corner.value, m.corner_size.value);
                assert!((new.0 - old.0).abs() < 0.12 && (new.1 - old.1).abs() < 0.06);
                old = new;
            }
            assert!((old.0 - seen).abs() < 0.01 && (old.1 - size).abs() < 0.01);
        }
    }
}
