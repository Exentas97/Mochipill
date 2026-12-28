use crate::model::View;

pub const CANVAS_W: f32 = 640.0;
// most pills fit in the middle, and a smaller picture is faster
const MIDDLE_W: f32 = 400.0;
pub const CANVAS_H: f32 = 410.0;
// room above the pill for the snow that piles up in winter
pub const TOP: f32 = 12.0;

// how wide the pills are that depend on what is in them
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub clock: f32,
    pub note: f32,
    pub clips: f32,
    // extra height of the home page
    pub home: f32,
    // width of the bar in games
    pub game: f32,
}

pub const USUAL: Room = Room {
    clock: 108.0,
    note: 180.0,
    clips: 5.0,
    home: 0.0,
    game: 206.0,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn center_x(&self) -> f32 {
        self.x + self.w / 2.0
    }
}

pub fn size(view: View, room: Room) -> (f32, f32) {
    match view {
        View::Clock => (room.clock, 34.0),
        View::Media => (230.0, 38.0),
        View::Song => (292.0, 56.0),
        View::Volume => (250.0, 38.0),
        View::Power => (196.0, 38.0),
        View::Connected => (250.0, 60.0),
        View::Note => (room.note, 38.0),
        View::Update => (196.0, 38.0),
        View::Game => (room.game, 30.0),
        View::Message => (308.0, 56.0),
        View::Call => (308.0, 60.0),
        View::Dashboard => (348.0, 106.0 + room.home + STRIP),
        View::Player => (372.0, 184.0 + STRIP),
        View::System => (600.0, 166.0 + STRIP),
        View::Calendar => (328.0, 192.0 + STRIP),
        View::Tools => (348.0, 176.0 + STRIP),
        View::Clipboard => (348.0, 56.0 + room.clips.max(1.0) * CLIP + STRIP),
    }
}

pub fn target(view: View, room: Room) -> Rect {
    let (w, h) = size(view, room);
    pill(top(view), w, h)
}

pub fn is_small(view: View) -> bool {
    !matches!(
        view,
        View::Dashboard
            | View::Player
            | View::System
            | View::Calendar
            | View::Tools
            | View::Clipboard
    )
}

// the music pill only grows for a new song, the cover and title stay in it
pub fn grows(from: View, to: View) -> bool {
    matches!(
        (from, to),
        (View::Media, View::Song) | (View::Song, View::Media)
    )
}

pub fn rolls(from: View, to: View) -> bool {
    if grows(from, to) {
        return false;
    }
    from == View::Connected || (to != View::Connected && is_small(from) && is_small(to))
}

// clock is home: away from it rolls up, back towards it rolls down
fn distance_from_home(view: View) -> u8 {
    match view {
        View::Clock => 0,
        View::Media => 1,
        View::Song => 2,
        View::Volume => 3,
        View::Power => 4,
        View::Note => 5,
        View::Update => 6,
        View::Game => 7,
        View::Message => 8,
        View::Call => 9,
        View::Connected
        | View::Dashboard
        | View::Player
        | View::System
        | View::Calendar
        | View::Tools
        | View::Clipboard => 10,
    }
}

pub fn rolls_up(from: View, to: View) -> bool {
    // the splash always leaves upwards
    from == View::Connected || distance_from_home(to) > distance_from_home(from)
}

// vertical offsets of the old and the new view, t from 0 to 1
pub fn roll(from: View, to: View, t: f32) -> (f32, f32) {
    if rolls_up(from, to) {
        let h = size(from, USUAL).1;
        (-h * t, h * (1.0 - t))
    } else {
        let h = size(to, USUAL).1;
        (h * t, -h * (1.0 - t))
    }
}

pub fn top(view: View) -> f32 {
    match view {
        // room to see the water fall
        View::Connected => 34.0,
        _ => TOP,
    }
}

pub fn cover(view: View) -> Option<Rect> {
    let p = target(view, USUAL);
    match view {
        View::Media => Some(Rect::new(p.x + 7.0, p.y + 7.0, 24.0, 24.0)),
        View::Song => Some(Rect::new(p.x + 9.0, p.y + 9.0, 38.0, 38.0)),
        View::Player => Some(Rect::new(p.x + 20.0, p.y + STRIP + 20.0, 66.0, 66.0)),
        _ => None,
    }
}

pub fn bars(view: View) -> Option<Rect> {
    let p = target(view, USUAL);
    match view {
        View::Media => Some(Rect::new(p.x + 194.0, p.y + 10.0, 22.0, 18.0)),
        View::Song => Some(Rect::new(p.x + 252.0, p.y + 19.0, 22.0, 18.0)),
        View::Player => Some(Rect::new(p.x + 328.0, p.y + STRIP + 43.0, 24.0, 20.0)),
        _ => None,
    }
}

// 0 when the pill has the size of `small`, 1 when it has the size of `big`
pub fn grown(width: f32, small: Rect, big: Rect) -> f32 {
    ((width - small.w) / (big.w - small.w)).clamp(0.0, 1.0)
}

// where the cover and sound bars wait inside a small pill that does not show them
pub fn tucked_in(view: View, room: Room) -> (Rect, Rect) {
    let (w, h) = size(view, room);
    let p = pill(TOP, w, h);
    let middle = p.y + p.h / 2.0;
    (
        Rect::new(p.x + 7.0, middle - 10.0, 20.0, 20.0),
        Rect::new(p.x + p.w - 29.0, middle - 7.0, 18.0, 14.0),
    )
}

pub fn pill(top: f32, w: f32, h: f32) -> Rect {
    Rect::new((CANVAS_W - w) / 2.0, top, w, h)
}

// left edge and width of the part that is drawn
pub fn drawn(pill_w: f32) -> (f32, f32) {
    if pill_w > MIDDLE_W - 26.0 {
        (0.0, CANVAS_W)
    } else {
        ((CANVAS_W - MIDDLE_W) / 2.0, MIDDLE_W)
    }
}

// on a narrow screen everything is smaller, so the widest page still fits
pub fn fitting(dpi: u32, screen_w: i32) -> u32 {
    let most = screen_w.max(1) as f32 * 96.0 / CANVAS_W;
    dpi.min(most as u32).max(24)
}

pub fn corner_radius(h: f32) -> f32 {
    (h / 2.0).min(38.0)
}

pub fn lower_edge(pill: Rect, inset: f32, fraction: f32) -> Vec<(f32, f32)> {
    use std::f32::consts::{FRAC_PI_2, PI};
    const STEPS: usize = 24;
    let corner = corner_radius(pill.h);
    let r = (corner - inset).max(0.0);
    let (left, right) = (pill.x + corner, pill.x + pill.w - corner);
    let y = pill.y + pill.h - corner;
    let arc = |x: f32, from: f32| {
        (0..=STEPS).map(move |i| {
            let angle = from - FRAC_PI_2 * i as f32 / STEPS as f32;
            (x + r * angle.cos(), y + r * angle.sin())
        })
    };
    let points: Vec<_> = arc(left, PI).chain(arc(right, FRAC_PI_2)).collect();
    let distance = |a: (f32, f32), b: (f32, f32)| (b.0 - a.0).hypot(b.1 - a.1);
    let total: f32 = points.windows(2).map(|p| distance(p[0], p[1])).sum();

    let mut remaining = total * fraction.clamp(0.0, 1.0);
    let mut covered = vec![points[0]];
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let step = distance(a, b);
        if step >= remaining {
            let t = if step > 0.0 { remaining / step } else { 0.0 };
            covered.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            break;
        }
        remaining -= step;
        covered.push(b);
    }
    covered
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    Previous,
    PlayPause,
    Next,
    Cover,
    Seek(f32),
}

impl Control {
    pub fn slot(self) -> usize {
        match self {
            Self::Previous => 0,
            Self::PlayPause => 1,
            Self::Next => 2,
            Self::Seek(_) => 3,
            Self::Cover => 6,
        }
    }
}

// the tabs along the top of the big views
pub const STRIP: f32 = 26.0;
const TAB: f32 = 30.0;
const TAB_GAP: f32 = 8.0;

pub fn tab_offset(index: usize, count: usize) -> f32 {
    (index as f32 - (count as f32 - 1.0) / 2.0) * (TAB + TAB_GAP)
}

pub fn tab(pill: Rect, offset: f32) -> Rect {
    let x = pill.center_x() + offset - TAB / 2.0;
    Rect::new(x, pill.y + 9.0, TAB, 22.0)
}

// a big view without its tabs
pub fn content(view: View) -> Rect {
    content_in(view, USUAL)
}

pub fn content_in(view: View, room: Room) -> Rect {
    let p = target(view, room);
    Rect::new(p.x, p.y + STRIP, p.w, p.h - STRIP)
}

pub fn tab_at(pill: Rect, count: usize, point: (f32, f32)) -> Option<usize> {
    (0..count).find(|&i| tab(pill, tab_offset(i, count)).contains(point))
}

// from one number of the system page to the next
pub const NUMBER: f32 = 103.0;
// how many drives fit on the card at once
pub const DRIVES: usize = 6;

// takes the room of the graphics card if there is none, `gone` is 1 then
pub fn storage_card(gone: f32) -> Rect {
    let p = target(View::System, USUAL);
    let more = NUMBER * gone;
    Rect::new(p.x + 336.0 - more, p.y + 44.0, 240.0 + more, 92.0)
}

// up to three below each other, then two in a row. the next page is one card lower
pub fn drive_row(card: Rect, count: usize, i: usize) -> Rect {
    const GAP: f32 = 20.0;
    let columns = if count > 3 { 2 } else { 1 };
    let rows = count.div_ceil(columns).min(DRIVES / 2);
    let (high, step) = match rows {
        1 => (42.0, 0.0),
        2 => (22.0, 40.0),
        _ => (19.0, 27.0),
    };
    let dots = if count > DRIVES { 8.0 } else { 0.0 };
    let all = high + step * (rows - 1) as f32;
    let w = (card.w - 30.0 - dots - GAP * (columns - 1) as f32) / columns as f32;
    let (page, i) = (i / DRIVES, i % DRIVES);
    let x = card.x + 15.0 + (i % columns) as f32 * (w + GAP);
    let y = card.y + (card.h - all) / 2.0 + (i / columns) as f32 * step;
    Rect::new(x, y + page as f32 * card.h, w, high)
}

pub fn month_arrows() -> [Rect; 2] {
    let p = content(View::Calendar);
    [p.x + 18.0, p.x + p.w - 46.0].map(|x| Rect::new(x, p.y + 11.0, 28.0, 24.0))
}

// minutes to add, then pause and reset
pub fn timer_buttons() -> [Rect; 6] {
    let p = content(View::Tools);
    let w = (p.w - 48.0 - 3.0 * 8.0) / 4.0;
    let chip = |i: f32| Rect::new(p.x + 24.0 + i * (w + 8.0), p.y + 84.0, w, 28.0);
    let round = |from_right: f32| Rect::new(p.x + p.w - from_right, p.y + 17.0, 36.0, 36.0);
    [
        chip(0.0),
        chip(1.0),
        chip(2.0),
        chip(3.0),
        round(104.0),
        round(60.0),
    ]
}

pub const GAME_CELL: f32 = 78.0;
// height of the quote on the home page
pub const QUOTE: f32 = 42.0;
// height of the weather on the home page
pub const WEATHER: f32 = 34.0;
// room under the quote for what happens at the end of the year
pub const EVENT: f32 = 58.0;
// the winter picture at the bottom of the home page, and the least room of its own.
// its top is mostly clear, so it can reach up beside the weather and the quote
pub const PICTURE: f32 = 138.0;
pub const WINTER: f32 = 80.0;

pub const CLIP: f32 = 31.0;

pub fn clip_row(index: usize) -> Rect {
    let p = content(View::Clipboard);
    let y = p.y + 40.0 + index as f32 * CLIP;
    Rect::new(p.x + 14.0, y, p.w - 28.0, CLIP - 3.0)
}

pub fn clear_button() -> Rect {
    let p = content(View::Clipboard);
    Rect::new(p.x + p.w - 48.0, p.y + 10.0, 26.0, 26.0)
}

// lock, sleep and restart
// answer, then decline
pub fn call_buttons() -> [Rect; 2] {
    let p = target(View::Call, USUAL);
    [48.0, 94.0].map(|from_right| {
        let x = p.x + p.w - from_right;
        Rect::new(x, p.y + 11.0, 38.0, 38.0)
    })
}

pub fn power_buttons() -> [Rect; 3] {
    let p = content(View::Tools);
    let w = (p.w - 48.0 - 2.0 * 8.0) / 3.0;
    [0.0, 1.0, 2.0].map(|i| Rect::new(p.x + 24.0 + i * (w + 8.0), p.y + 124.0, w, 34.0))
}

// row 0 has the names of the days
pub fn month_cell(row: usize, column: usize) -> Rect {
    let p = content(View::Calendar);
    let w = (p.w - 36.0) / 7.0;
    let (x, y) = (p.x + 18.0 + column as f32 * w, p.y + 37.0);
    Rect::new(x, y + row as f32 * 21.0, w, 21.0)
}

const BUTTON: f32 = 44.0;

pub fn buttons(pill: Rect) -> [(Control, Rect); 3] {
    let y = pill.y + 128.0;
    let at = |dx: f32| Rect::new(pill.center_x() + dx - BUTTON / 2.0, y, BUTTON, BUTTON);
    [
        (Control::Previous, at(-58.0)),
        (Control::PlayPause, at(0.0)),
        (Control::Next, at(58.0)),
    ]
}

pub fn progress_bar(pill: Rect) -> Rect {
    Rect::new(pill.x + 22.0, pill.y + 104.0, pill.w - 44.0, 5.0)
}

pub fn volume_bar(pill: Rect) -> Rect {
    Rect::new(pill.x + 44.0, pill.y + 16.5, 150.0, 5.0)
}

pub fn volume_at(pill: Rect, x: f32) -> f32 {
    let bar = volume_bar(pill);
    ((x - bar.x) / bar.w).clamp(0.0, 1.0)
}

pub fn over_volume_bar(pill: Rect, point: (f32, f32)) -> bool {
    let bar = volume_bar(pill);
    Rect::new(bar.x - 8.0, pill.y, bar.w + 16.0, pill.h).contains(point)
}

pub fn hit(pill: Rect, point: (f32, f32)) -> Option<Control> {
    if let Some((control, _)) = buttons(pill).into_iter().find(|(_, r)| r.contains(point)) {
        return Some(control);
    }
    if cover(View::Player).is_some_and(|r| r.contains(point)) {
        return Some(Control::Cover);
    }
    let bar = progress_bar(pill);
    let target = Rect::new(bar.x, bar.y - 6.0, bar.w, bar.h + 12.0);
    target
        .contains(point)
        .then(|| Control::Seek(((point.0 - bar.x) / bar.w).clamp(0.0, 1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::anim::Spring;

    const ALL: [View; 17] = [
        View::Call,
        View::Message,
        View::Game,
        View::Clock,
        View::Media,
        View::Song,
        View::Volume,
        View::Power,
        View::Connected,
        View::Update,
        View::Note,
        View::Dashboard,
        View::Player,
        View::System,
        View::Calendar,
        View::Tools,
        View::Clipboard,
    ];

    fn player() -> Rect {
        content(View::Player)
    }

    #[test]
    fn every_transition_stays_inside_the_canvas() {
        for from in ALL {
            for to in ALL {
                let (w0, h0) = size(from, USUAL);
                let (w1, h1) = size(to, USUAL);
                let (mut w, mut h) = (Spring::fluid(w0), Spring::fluid(h0));
                let mut y = Spring::fluid(top(from));
                y.target = top(to);
                w.target = w1;
                h.target = h1;
                for _ in 0..240 {
                    w.step(1.0 / 120.0);
                    h.step(1.0 / 120.0);
                    y.step(1.0 / 120.0);
                    let r = pill(y.value, w.value, h.value);
                    assert!(r.x >= 0.0 && r.y + r.h <= CANVAS_H, "{from:?} -> {to:?}");
                    assert!(r.w > 0.0 && r.h > 0.0);
                }
            }
        }
    }

    #[test]
    fn only_wide_pages_need_the_whole_canvas() {
        for view in ALL {
            let pill = target(view, USUAL);
            let (x, w) = drawn(pill.w);
            assert!(pill.x >= x + 13.0 && pill.x + pill.w <= x + w - 13.0);
            // whole pixels on every usual screen, or the text gets blurry
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25] {
                assert_eq!((x * scale).fract(), 0.0, "{view:?}");
            }
        }
    }

    #[test]
    fn narrow_screens_make_it_smaller() {
        assert_eq!(fitting(96, 1366), 96);
        assert_eq!(fitting(192, 3840), 192);
        for (dpi, screen) in [(192, 1080), (120, 768), (96, 480), (96, 0)] {
            let fits = CANVAS_W * fitting(dpi, screen) as f32 / 96.0 <= screen.max(160) as f32;
            assert!(fits, "{dpi} {screen}");
        }
    }

    #[test]
    fn buttons_and_bar_are_inside_the_player_and_do_not_overlap() {
        let p = player();
        let b = buttons(p).map(|(_, r)| r);
        assert!(b[0].x + b[0].w <= b[1].x && b[1].x + b[1].w <= b[2].x);
        assert!(b.iter().all(|r| r.y + r.h <= p.y + p.h));
        let bar = progress_bar(p);
        assert!(bar.y + bar.h + 6.0 <= b[0].y);
        assert!(bar.x > p.x && bar.x + bar.w < p.x + p.w);
    }

    #[test]
    fn cover_and_bars_are_inside_their_view() {
        for view in ALL {
            let p = target(view, USUAL);
            for r in [cover(view), bars(view)].into_iter().flatten() {
                assert!(r.x > p.x && r.x + r.w < p.x + p.w, "{view:?}");
                assert!(r.y > p.y && r.y + r.h < p.y + p.h, "{view:?}");
            }
        }
    }

    #[test]
    fn lower_edge_covers_the_requested_share() {
        let p = target(View::Power, USUAL);
        let end = |fraction| *lower_edge(p, 1.0, fraction).last().unwrap();
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1) < 0.1;
        let y = p.y + p.h - corner_radius(p.h);
        assert!(near(end(0.0), (p.x + 1.0, y)));
        assert!(near(end(0.5), (p.center_x(), p.y + p.h - 1.0)));
        assert!(near(end(1.0), (p.x + p.w - 1.0, y)));
        assert!(near(end(7.0), end(1.0)));
        assert!(lower_edge(p, 1.0, 1.0)
            .iter()
            .all(|&point| p.contains(point)));
    }

    #[test]
    fn small_views_roll_into_each_other() {
        assert!(rolls(View::Clock, View::Media));
        assert!(rolls(View::Media, View::Clock));
        assert!(rolls(View::Connected, View::Player));
        assert!(!rolls(View::Media, View::Player));
        assert!(!rolls(View::Clock, View::Connected));
    }

    #[test]
    fn going_back_reverses_the_roll() {
        let small = ALL
            .into_iter()
            .filter(|v| is_small(*v) && *v != View::Connected);
        for from in small.clone() {
            for to in small.clone().filter(|to| *to != from) {
                assert_ne!(rolls_up(from, to), rolls_up(to, from), "{from:?} {to:?}");
            }
        }
        assert!(rolls_up(View::Clock, View::Media));
        assert!(rolls_up(View::Connected, View::Clock));
        for (from, to) in [(View::Clock, View::Media), (View::Media, View::Clock)] {
            assert_eq!(roll(from, to, 0.0).0, 0.0);
            assert_eq!(roll(from, to, 1.0).1, 0.0);
        }
    }

    #[test]
    fn any_number_of_drives_fits_the_card() {
        for card in [storage_card(0.0), storage_card(1.0)] {
            let p = target(View::System, USUAL);
            assert!(card.x > p.x && card.x + card.w < p.x + p.w);
            for count in 1..=26 {
                let rows: Vec<_> = (0..count).map(|i| drive_row(card, count, i)).collect();
                for (i, r) in rows.iter().enumerate() {
                    let y = r.y - (i / DRIVES) as f32 * card.h;
                    assert!(r.w > 80.0 && r.x > card.x && r.x + r.w < card.x + card.w);
                    assert!(y > card.y + 5.0 && y + r.h < card.y + card.h - 5.0);
                    for other in &rows[..i] {
                        let beside = other.x + other.w < r.x || r.x + r.w < other.x;
                        assert!(beside || other.y + other.h < r.y, "{count} {i}");
                    }
                }
            }
        }
    }

    #[test]
    fn hit_finds_each_button() {
        let p = player();
        for (control, r) in buttons(p) {
            assert_eq!(hit(p, (r.center_x(), r.y + r.h / 2.0)), Some(control));
        }
        assert_eq!(hit(p, (p.x + 50.0, p.y + 50.0)), Some(Control::Cover));
        assert_eq!(hit(p, (p.x + 2.0, p.y + 2.0)), None);
    }

    #[test]
    fn seek_maps_to_a_fraction() {
        let p = player();
        let bar = progress_bar(p);
        assert_eq!(hit(p, (bar.x, bar.y)), Some(Control::Seek(0.0)));
        match hit(p, (bar.center_x(), bar.y - 4.0)) {
            Some(Control::Seek(f)) => assert!((f - 0.5).abs() < 0.001),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn tabs_are_inside_and_found() {
        for view in [View::Dashboard, View::Player, View::System] {
            let p = target(view, USUAL);
            for count in 1..=6 {
                for i in 0..count {
                    let r = tab(p, tab_offset(i, count));
                    assert!(r.x > p.x + 20.0 && r.y + r.h < p.y + p.h);
                    let middle = (r.center_x(), r.y + 5.0);
                    assert_eq!(tab_at(p, count, middle), Some(i));
                }
            }
        }
        let play = buttons(player())[1].1;
        assert!(play.y + play.h <= player().y + player().h);
        let cover = cover(View::Player).unwrap();
        assert!(cover.y > tab(target(View::Player, USUAL), 0.0).y + 22.0);
    }
}
