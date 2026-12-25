// what decorates the top right corner is measured from there: across, then down
pub const WIDE: f32 = 84.0;
pub const TALL: f32 = 92.0;
// room for what starts outside the pill
pub const SPARE: f32 = 12.0;

pub type Spot = (f32, f32);

#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    pub from: Spot,
    pub to: Spot,
    pub width: f32,
    pub tint: [f32; 4],
}

// a small light, with its size and how bright it is
pub type Glow = (Spot, f32, f32);

// not on the tabs or the text of the home page
pub fn clear((x, y): Spot) -> bool {
    x < 72.0 && y < TALL && (x < 27.0 || y < 48.0)
}

pub fn mixed(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
