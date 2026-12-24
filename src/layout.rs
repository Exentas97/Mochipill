//! Sizes and hit testing, in device-independent pixels.

use crate::model::View;

/// The transparent window the island is drawn into.
pub const CANVAS_W: f32 = 400.0;
pub const CANVAS_H: f32 = 184.0;
/// Gap between the top of the screen and the island.
pub const TOP: f32 = 8.0;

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

pub fn size(view: View, has_battery: bool) -> (f32, f32) {
    match view {
        View::Clock if has_battery => (148.0, 32.0),
        View::Clock => (104.0, 32.0),
        View::Media => (216.0, 32.0),
        View::Volume => (232.0, 36.0),
        View::Power => (208.0, 36.0),
        View::Dashboard => (330.0, 100.0),
        View::Player => (360.0, 152.0),
    }
}

pub fn pill(w: f32, h: f32) -> Rect {
    Rect::new((CANVAS_W - w) / 2.0, TOP, w, h)
}

pub fn corner_radius(h: f32) -> f32 {
    (h / 2.0).min(30.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    Previous,
    PlayPause,
    Next,
    /// Fraction of the track, 0.0 to 1.0.
    Seek(f32),
}

const BUTTON: f32 = 34.0;

/// Previous, play/pause and next, left to right.
pub fn buttons(pill: Rect) -> [(Control, Rect); 3] {
    let y = pill.y + 107.0;
    let at = |dx: f32| Rect::new(pill.center_x() + dx - BUTTON / 2.0, y, BUTTON, BUTTON);
    [
        (Control::Previous, at(-52.0)),
        (Control::PlayPause, at(0.0)),
        (Control::Next, at(52.0)),
    ]
}

/// The visible progress line.
pub fn progress_bar(pill: Rect) -> Rect {
    Rect::new(pill.x + 60.0, pill.y + 90.0, pill.w - 120.0, 4.0)
}

pub fn hit(pill: Rect, point: (f32, f32)) -> Option<Control> {
    if let Some((control, _)) = buttons(pill).into_iter().find(|(_, r)| r.contains(point)) {
        return Some(control);
    }
    let bar = progress_bar(pill);
    // The line is thin, so accept clicks a little above and below it.
    let target = Rect::new(bar.x, bar.y - 6.0, bar.w, bar.h + 12.0);
    target
        .contains(point)
        .then(|| Control::Seek(((point.0 - bar.x) / bar.w).clamp(0.0, 1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anim::Spring;

    const ALL: [View; 6] = [
        View::Clock,
        View::Media,
        View::Volume,
        View::Power,
        View::Dashboard,
        View::Player,
    ];

    fn player() -> Rect {
        let (w, h) = size(View::Player, false);
        pill(w, h)
    }

    #[test]
    fn every_transition_stays_inside_the_canvas() {
        for from in ALL {
            for to in ALL {
                let (w0, h0) = size(from, false);
                let (w1, h1) = size(to, false);
                let (mut w, mut h) = (Spring::bouncy(w0), Spring::bouncy(h0));
                w.target = w1;
                h.target = h1;
                for _ in 0..240 {
                    w.step(1.0 / 120.0);
                    h.step(1.0 / 120.0);
                    let r = pill(w.value, h.value);
                    assert!(r.x >= 0.0 && r.y + r.h <= CANVAS_H, "{from:?} -> {to:?}");
                    assert!(r.w > 0.0 && r.h > 0.0);
                }
            }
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
    fn hit_finds_each_button() {
        let p = player();
        for (control, r) in buttons(p) {
            assert_eq!(hit(p, (r.center_x(), r.y + r.h / 2.0)), Some(control));
        }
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
}
