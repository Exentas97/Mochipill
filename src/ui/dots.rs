// numbers made of little lamps, which fade on and off on their own
const DIGITS: [[u8; 7]; 10] = [
    [
        0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
    ],
    [
        0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ],
    [
        0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
    ],
    [
        0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
    ],
    [
        0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
    ],
    [
        0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
    ],
    [
        0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
    ],
    [
        0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
    ],
    [
        0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
    ],
    [
        0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110,
    ],
];
const FADE: f32 = 0.28;

pub const COLUMNS: usize = 5;
pub const ROWS: usize = 7;
const LAMPS: usize = COLUMNS * ROWS;

// a share from 0 to 100
#[derive(Clone, Debug)]
pub struct Dots {
    percent: u32,
    lamps: [[f32; LAMPS]; 2],
    hundred: f32,
}

impl Default for Dots {
    fn default() -> Self {
        let mut new = Self {
            percent: 0,
            lamps: [[0.0; LAMPS]; 2],
            hundred: 0.0,
        };
        new.jump();
        new
    }
}

impl Dots {
    pub fn show(&mut self, share: f32) {
        self.percent = (share.clamp(0.0, 1.0) * 100.0).round() as u32;
    }

    // straight there, while nobody can see it
    pub fn jump(&mut self) {
        self.step(FADE);
    }

    // true while something still changes
    pub fn step(&mut self, dt: f32) -> bool {
        let most = dt / FADE;
        let mut moved = false;
        let mut near = |value: &mut f32, lit: bool| {
            let goal = if lit { 1.0 } else { 0.0 };
            moved |= *value != goal;
            *value += (goal - *value).clamp(-most, most);
        };
        // below ten the first cell stays dark
        let first = (self.percent >= 10).then_some(self.percent / 10 % 10);
        for (lamps, digit) in self.lamps.iter_mut().zip([first, Some(self.percent % 10)]) {
            for (i, lamp) in lamps.iter_mut().enumerate() {
                let bit = 1 << (COLUMNS - 1 - i % COLUMNS);
                let lit = digit.is_some_and(|d| DIGITS[d as usize][i / COLUMNS] & bit != 0);
                near(lamp, lit);
            }
        }
        near(&mut self.hundred, self.percent >= 100);
        moved
    }

    // how bright each lamp of the tens or the ones is, row by row
    pub fn lamps(&self, digit: usize) -> &[f32; LAMPS] {
        &self.lamps[digit]
    }

    // 1 when there is a third digit in front
    pub fn hundred(&self) -> f32 {
        self.hundred
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(dots: &Dots, digit: usize) -> usize {
        dots.lamps(digit).iter().filter(|l| **l == 1.0).count()
    }

    #[test]
    fn lamps_fade_and_settle() {
        let mut dots = Dots::default();
        assert_eq!((lit(&dots, 0), lit(&dots, 1)), (0, 19));
        dots.show(0.41);
        let mut frames = 0;
        let mut before = dots.lamps(1).to_vec();
        while dots.step(1.0 / 60.0) {
            for (a, b) in before.iter().zip(dots.lamps(1)) {
                assert!((a - b).abs() < 0.07, "no jump");
            }
            before = dots.lamps(1).to_vec();
            frames += 1;
            assert!(frames < 60);
        }
        assert_eq!((lit(&dots, 0), lit(&dots, 1)), (14, 10));
    }

    #[test]
    fn all_of_it_has_three_digits() {
        let mut dots = Dots::default();
        for (share, hundred) in [(0.994, 0.0), (0.996, 1.0), (7.0, 1.0), (f32::NAN, 0.0)] {
            dots.show(share);
            dots.jump();
            assert_eq!(dots.hundred(), hundred, "{share}");
        }
    }
}
