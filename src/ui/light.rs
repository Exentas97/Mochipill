use crate::season::corner::mixed;

type Rgb = [f32; 3];

// the light inside the glass, by the hour: from above, then from below
const DAY: [(f32, Rgb, Rgb); 12] = [
    (0.0, [0.10, 0.24, 0.62], [0.06, 0.36, 0.46]),
    (4.5, [0.14, 0.26, 0.62], [0.30, 0.22, 0.48]),
    (5.8, [0.56, 0.30, 0.58], [0.40, 0.24, 0.60]),
    (7.0, [0.96, 0.48, 0.38], [0.26, 0.36, 0.78]),
    (8.6, [0.62, 0.40, 0.68], [0.16, 0.46, 0.72]),
    (10.5, [0.12, 0.46, 0.90], [0.06, 0.58, 0.62]),
    (15.0, [0.12, 0.42, 0.88], [0.10, 0.60, 0.54]),
    (16.6, [0.68, 0.36, 0.56], [0.42, 0.28, 0.44]),
    (18.0, [0.97, 0.50, 0.20], [0.66, 0.16, 0.34]),
    (19.3, [0.66, 0.26, 0.46], [0.60, 0.18, 0.40]),
    (20.7, [0.16, 0.30, 0.74], [0.62, 0.20, 0.34]),
    (24.0, [0.10, 0.24, 0.62], [0.06, 0.36, 0.46]),
];

pub fn at(hour: f32) -> (Rgb, Rgb) {
    let hour = hour.rem_euclid(24.0);
    let next = DAY.iter().position(|(h, ..)| *h > hour).unwrap_or(1);
    let (from, to) = (DAY[next - 1], DAY[next]);
    let t = (hour - from.0) / (to.0 - from.0);
    let t = t * t * (3.0 - 2.0 * t);
    (mixed(from.1, to.1, t), mixed(from.2, to.2, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minute_changes_almost_nothing() {
        for minute in 0..24 * 60 {
            let (a, b) = at(minute as f32 / 60.0);
            let (c, d) = at((minute + 1) as f32 / 60.0);
            let far = |a: Rgb, b: Rgb| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max);
            assert!(far(a, c) < 0.012 && far(b, d) < 0.012, "at {minute}");
        }
    }
}
