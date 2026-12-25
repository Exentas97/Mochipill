use crate::weather::{Sky, Weather};

// what falls or shines behind the home page
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Rain,
    Snow,
    Stars,
    Confetti,
    Crescent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speck {
    // parts of the width and height
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub light: f32,
}

impl Scene {
    pub fn of(weather: Weather) -> Option<Self> {
        match weather.sky {
            Sky::Rain | Sky::Thunder => Some(Self::Rain),
            Sky::Snow => Some(Self::Snow),
            Sky::Clear | Sky::Partly if !weather.day => Some(Self::Stars),
            _ => None,
        }
    }

    // the same moment always looks the same
    pub fn specks(self, now: f64) -> Vec<Speck> {
        let count = match self {
            Self::Rain => 34,
            Self::Snow => 38,
            Self::Stars | Self::Crescent => 26,
            Self::Confetti => 40,
        };
        (0..count).map(|i| self.speck(i, now)).collect()
    }

    fn speck(self, i: u32, now: f64) -> Speck {
        let [x, start, pace, near] = [0, 1, 2, 3].map(|k| random(i * 4 + k));
        // fades at both ends, so nothing pops up
        let fall = |seconds: f32| {
            let y = (now / f64::from(seconds) + f64::from(start)).rem_euclid(1.0) as f32;
            (y, (y * 6.0).min((1.0 - y) * 4.0).clamp(0.0, 1.0))
        };
        match self {
            Self::Rain => {
                let (y, seen) = fall(0.75 + 0.5 * pace);
                Speck {
                    x,
                    y,
                    size: 7.0 + 6.0 * near,
                    light: seen * (0.16 + 0.22 * near),
                }
            }
            Self::Snow => {
                let (y, seen) = fall(5.0 + 5.0 * pace);
                let sway = (now as f32 * (0.5 + pace) + start * 6.3).sin();
                Speck {
                    x: x + 0.012 * sway,
                    y,
                    size: 0.8 + 1.1 * near,
                    light: seen * (0.25 + 0.4 * near),
                }
            }
            Self::Confetti => {
                let (y, seen) = fall(4.0 + 4.0 * pace);
                let sway = (now as f32 * (0.8 + pace) + start * 6.3).sin();
                Speck {
                    x: x + 0.018 * sway,
                    y,
                    size: 1.0 + 0.9 * near,
                    light: seen * (0.35 + 0.4 * near),
                }
            }
            Self::Stars | Self::Crescent => {
                let turn = now * f64::from(0.6 + 1.2 * pace) + f64::from(start) * 6.3;
                Speck {
                    x,
                    y: start * 0.9 + 0.05,
                    size: 0.5 + 0.7 * near,
                    light: 0.22 + 0.4 * near * (0.5 + 0.5 * turn.sin() as f32),
                }
            }
        }
    }
}

// 0 to 1, different for each number but always the same for one
pub fn random(n: u32) -> f32 {
    let mut n = n.wrapping_add(1).wrapping_mul(0x9E37_79B9);
    n = (n ^ (n >> 15)).wrapping_mul(0x85EB_CA6B);
    n = (n ^ (n >> 13)).wrapping_mul(0xC2B2_AE35);
    ((n ^ (n >> 16)) >> 8) as f32 / (1 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_jumps_while_it_can_be_seen() {
        for scene in [Scene::Rain, Scene::Snow, Scene::Stars, Scene::Confetti] {
            let mut old = scene.specks(1000.0);
            for frame in 1..1200 {
                let new = scene.specks(1000.0 + f64::from(frame) / 60.0);
                for (a, b) in old.iter().zip(&new) {
                    assert!((a.light - b.light).abs() < 0.08, "{scene:?} blinks");
                    let moved = (a.x - b.x).abs() + (a.y - b.y).abs();
                    let seen = a.light.min(b.light) > 0.05;
                    assert!(!seen || moved < 0.05, "{scene:?} jumps");
                }
                old = new;
            }
        }
    }

    #[test]
    fn follows_the_weather() {
        let weather = |sky, day| Weather {
            celsius: 0.0,
            sky,
            day,
        };
        assert_eq!(Scene::of(weather(Sky::Rain, true)), Some(Scene::Rain));
        assert_eq!(Scene::of(weather(Sky::Clear, false)), Some(Scene::Stars));
        assert_eq!(Scene::of(weather(Sky::Clear, true)), None);
    }
}
