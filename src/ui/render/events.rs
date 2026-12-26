// the strip under the quote, different on each of the last days of the year
use super::*;

const RED: Color = [0.84, 0.13, 0.16, 1.0];
const FUR: Color = [0.96, 0.96, 0.98, 1.0];
const SKIN: Color = [0.98, 0.76, 0.62, 1.0];
const COAL: Color = [0.07, 0.07, 0.09, 1.0];
const BOOT: Color = [0.24, 0.16, 0.13, 1.0];
const BROWN: Color = [0.62, 0.40, 0.22, 1.0];
const COOKIE: Color = [0.80, 0.52, 0.26, 1.0];
const PINE: Color = [0.16, 0.62, 0.38, 1.0];
const YELLOW: Color = [1.0, 0.80, 0.30, 1.0];
const CARROT: Color = [0.96, 0.55, 0.15, 1.0];
const NIGHT: Color = [0.20, 0.24, 0.36, 1.0];
const PINK: Color = [1.0, 0.45, 0.68, 1.0];
const SKY: Color = [0.35, 0.78, 1.0, 1.0];

impl Renderer {
    pub(super) fn event(&self, f: &Frame, p: Rect, event: Event) -> Result<()> {
        let o = f.opacity * arrive(f.open, LAST.0, LAST.1);
        let top = p.y + 96.0 + layout::WEATHER * f.weather + layout::QUOTE * f.quote;
        let ground = top + layout::EVENT - 8.0;
        let year = f.model.today.year;
        match event {
            Event::Countdown => {
                self.fireworks(f, p, top, 2, o)?;
                let left = ((24.0 - f.model.daylight) * 60.0).round().max(1.0) as u32;
                let words = format!("{} in {}", year + 1, minutes_text(left));
                let line = Rect::new(p.x, top + 20.0, p.w, 24.0);
                self.text(&words, line, 17.0, BOLD, CENTER, YELLOW, o)
            }
            Event::NewYear => {
                self.fireworks(f, p, top, 6, o)?;
                let words = format!("Happy New Year {year}!");
                let line = Rect::new(p.x, top + 18.0, p.w, 28.0);
                self.text(&words, line, 19.0, BOLD, CENTER, YELLOW, o)
            }
            Event::Snowman => self.snowman(f, p, ground - 37.0),
            _ => {
                self.snowman(f, p, ground - 37.0)?;
                self.visitor(f, p, event, ground, o)
            }
        }
    }

    // someone walks in, puts something down, says hello and leaves
    fn visitor(&self, f: &Frame, p: Rect, event: Event, ground: f32, o: f32) -> Result<()> {
        let now = visit::moment(self.visit_since.map_or(0.0, |since| f.now - since));
        let stop = p.x + p.w - 112.0;
        let x = p.x - 30.0 + (stop - p.x + 30.0) * now.along;
        let step = if now.walking {
            (f.now as f32 * 9.0).sin()
        } else {
            0.0
        };
        let y = ground - step.abs() * 2.0;
        // the arm, or the head, goes up while saying hello
        let wave = if now.talks {
            -9.0 + (f.now as f32 * 8.0).sin() * 3.0
        } else {
            0.0
        };
        let way = if now.leaving { -1.0 } else { 1.0 };
        self.stretched((way, 1.0), (x, y), || match event {
            Event::Reindeer => self.reindeer((x, y), step, wave, o),
            Event::Penguin => self.penguin((x, y), step, wave, o),
            Event::Gingerbread => self.gingerbread((x, y), step, wave, o),
            _ => self.elf((x, y), step, wave, o),
        })?;

        if let Some(down) = now.gift {
            // out of the hand in an arc, onto the ground
            let spot = stop + 30.0;
            let gx = stop - 13.0 + (spot - stop + 13.0) * down;
            let gy = ground - 20.0 * (1.0 - down) - 24.0 * (down * std::f32::consts::PI).sin();
            let o = o * now.gift_seen;
            if event == Event::Rocket {
                self.rocket(f, (gx, gy), ease(now.lid), o)?;
            } else {
                self.gift(f, (gx, gy), ease(now.lid), o)?;
            }
        }
        if now.talks {
            let words = match event {
                Event::Reindeer => "Jingle jingle!".to_owned(),
                Event::Penguin => "Brr... hello!".to_owned(),
                Event::Gingerbread => "Sweet days!".to_owned(),
                _ => format!("Almost {}!", f.model.today.year + 1),
            };
            let bubble = Rect::new(stop - 116.0, ground - 44.0, 96.0, 20.0);
            self.pane(bubble, 10.0, 0.22, WHITE, o)?;
            self.text(&words, bubble, 12.0, BOLD, CENTER, WHITE, o)?;
        }
        Ok(())
    }

    fn block(&self, (x, y): (f32, f32), r: Rect, round: f32, tint: Color, o: f32) -> Result<()> {
        self.fill(Rect::new(x + r.x, y + r.y, r.w, r.h), round, tint, o)
    }

    fn dot(&self, (x, y): (f32, f32), dx: f32, dy: f32, r: f32, tint: Color, o: f32) -> Result<()> {
        let area = Rect::new(x + dx - r, y + dy - r, r * 2.0, r * 2.0);
        self.fill(area, r, tint, o)
    }

    // all of them face right, and stand on `at`
    // all of them face right, and stand on `at`
    fn reindeer(&self, at: (f32, f32), step: f32, wave: f32, o: f32) -> Result<()> {
        let block = |x, y, w, h, round, tint| self.block(at, Rect::new(x, y, w, h), round, tint, o);
        let dot = |x, y, r, tint| self.dot(at, x, y, r, tint, o);
        let line = |from: (f32, f32), to: (f32, f32)| {
            let points = [from, to].map(|(x, y)| point(at.0 + x, at.1 + y));
            self.line_through(&points, 2.0, COOKIE, o)
        };
        for (x, way) in [(-13.0, 1.0), (-8.0, -1.0), (3.0, 1.0), (8.0, -1.0)] {
            block(x + step * way * 3.0, -11.0, 3.5, 11.0, 1.5, BOOT)?;
        }
        block(-15.0, -23.0, 29.0, 15.0, 7.0, BROWN)?;
        dot(-15.0, -20.0, 2.5, FUR)?;
        let up = wave * 0.4;
        block(7.0, -31.0 + up, 8.0, 16.0, 4.0, BROWN)?;
        dot(14.0, -31.0 + up, 6.5, BROWN)?;
        block(15.0, -32.0 + up, 9.0, 7.0, 3.5, BROWN)?;
        dot(23.0, -29.0 + up, 2.6, RED)?;
        dot(16.0, -33.0 + up, 1.2, COAL)?;
        for side in [-1.0, 1.0] {
            let top = (13.0 + side * 6.0, -45.0 + up);
            line((13.0 + side * 2.0, -36.0 + up), top)?;
            line(
                (13.0 + side * 4.5, -41.0 + up),
                (13.0 + side * 9.0, -42.0 + up),
            )?;
        }
        // the collar and its bell
        block(6.0, -23.0, 10.0, 3.0, 1.5, RED)?;
        dot(14.0, -19.0, 2.5, YELLOW)
    }

    fn penguin(&self, at: (f32, f32), step: f32, wave: f32, o: f32) -> Result<()> {
        let block = |x, y, w, h, round, tint| self.block(at, Rect::new(x, y, w, h), round, tint, o);
        let dot = |x, y, r, tint| self.dot(at, x, y, r, tint, o);
        block(-9.0 + step * 3.0, -4.0, 9.0, 4.0, 2.0, CARROT)?;
        block(1.0 - step * 3.0, -4.0, 9.0, 4.0, 2.0, CARROT)?;
        block(-11.0, -34.0, 22.0, 32.0, 11.0, NIGHT)?;
        block(-5.0, -26.0, 15.0, 22.0, 7.5, FUR)?;
        dot(4.0, -28.0, 2.6, FUR)?;
        dot(5.0, -28.0, 1.4, COAL)?;
        block(8.0, -25.0, 8.0, 4.0, 2.0, CARROT)?;
        // a woolly hat
        block(-8.0, -39.0, 16.0, 8.0, 4.0, RED)?;
        dot(0.0, -40.0, 3.0, FUR)?;
        // the wing
        block(-10.0, -20.0 + wave, 7.0, 13.0, 3.5, SKY)
    }

    fn gingerbread(&self, at: (f32, f32), step: f32, wave: f32, o: f32) -> Result<()> {
        let block = |x, y, w, h, round, tint| self.block(at, Rect::new(x, y, w, h), round, tint, o);
        let dot = |x, y, r, tint| self.dot(at, x, y, r, tint, o);
        block(-8.0 + step * 4.0, -13.0, 7.0, 13.0, 3.5, COOKIE)?;
        block(1.0 - step * 4.0, -13.0, 7.0, 13.0, 3.5, COOKIE)?;
        block(-15.0, -26.0, 12.0, 6.0, 3.0, COOKIE)?;
        block(3.0, -26.0 + wave, 13.0, 6.0, 3.0, COOKIE)?;
        block(-8.0, -29.0, 16.0, 19.0, 6.0, COOKIE)?;
        dot(0.0, -36.0, 9.0, COOKIE)?;
        // icing
        dot(0.0, -38.0, 1.4, FUR)?;
        dot(5.0, -38.0, 1.4, FUR)?;
        block(0.0, -34.0, 6.0, 2.0, 1.0, FUR)?;
        dot(1.0, -23.0, 1.8, PINE)?;
        dot(1.0, -17.0, 1.8, RED)
    }

    fn elf(&self, at: (f32, f32), step: f32, wave: f32, o: f32) -> Result<()> {
        let block = |x, y, w, h, round, tint| self.block(at, Rect::new(x, y, w, h), round, tint, o);
        let dot = |x, y, r, tint| self.dot(at, x, y, r, tint, o);
        block(-7.0 + step * 4.0, -9.0, 7.0, 9.0, 3.0, RED)?;
        block(1.0 - step * 4.0, -9.0, 7.0, 9.0, 3.0, RED)?;
        block(-8.0, -25.0, 16.0, 18.0, 6.0, PINE)?;
        block(-8.0, -14.0, 16.0, 3.0, 1.0, YELLOW)?;
        dot(1.0, -31.0, 7.0, SKIN)?;
        dot(4.0, -32.0, 1.2, COAL)?;
        // a pointed hat with a bell
        block(-7.0, -40.0, 15.0, 5.0, 2.5, PINE)?;
        block(-5.0, -45.0, 9.0, 7.0, 3.0, PINE)?;
        block(-9.0, -47.0, 7.0, 4.0, 2.0, PINE)?;
        dot(-10.0, -45.0, 2.2, YELLOW)?;
        block(4.0, -22.0 + wave * 0.5, 10.0, 5.0, 2.5, PINE)?;
        dot(14.0, -19.5 + wave, 2.6, SKIN)
    }

    // the lid comes off and sparks fly out
    fn gift(&self, f: &Frame, at: (f32, f32), open: f32, o: f32) -> Result<()> {
        let part = |x, y, w, h, tint| self.block(at, Rect::new(x, y, w, h), 1.5, tint, o);
        part(-8.0, -12.0, 16.0, 12.0, PINE)?;
        part(-2.0, -12.0, 4.0, 12.0, YELLOW)?;
        let up = 9.0 * open;
        part(-9.0, -16.0 - up, 18.0, 4.5, PINE)?;
        part(-5.0, -19.0 - up, 4.0, 3.5, YELLOW)?;
        part(1.0, -19.0 - up, 4.0, 3.5, YELLOW)?;
        for i in 0..5 {
            let share = (f.now as f32 * 0.9 + i as f32 * 0.2).fract();
            let dx = (i as f32 - 2.0) * 7.0 * share;
            let spark = point(at.0 + dx, at.1 - 14.0 - 26.0 * share);
            self.shine(spark, 3.5, YELLOW, o * open * (1.0 - share))?;
        }
        Ok(())
    }

    // stands on the ground, then takes off
    fn rocket(&self, f: &Frame, (x, y): (f32, f32), fly: f32, o: f32) -> Result<()> {
        let at = (x, y - 26.0 * fly);
        let o = o * (1.0 - ease((fly - 0.8) / 0.2));
        self.block(at, Rect::new(-1.0, -8.0, 2.0, 8.0), 0.5, BROWN, o)?;
        self.block(at, Rect::new(-4.0, -24.0, 8.0, 17.0), 3.0, RED, o)?;
        self.dot(at, 0.0, -25.0, 3.5, YELLOW, o)?;
        if fly > 0.0 {
            let flicker = 3.0 + (f.now as f32 * 30.0).sin();
            self.shine(point(at.0, at.1), flicker * 2.0, CARROT, o)?;
        }
        if fly >= 1.0 {
            self.burst((x, y - 36.0), (f.now as f32 * 1.2).fract(), YELLOW, 1.0)?;
        }
        Ok(())
    }

    // one firework, `age` from 0 when it goes off to 1 when it is gone
    fn burst(&self, (x, y): (f32, f32), age: f32, tint: Color, o: f32) -> Result<()> {
        let far = 4.0 + 20.0 * ease(age);
        for i in 0..10 {
            let (sin, cos) = (i as f32 / 10.0 * std::f32::consts::TAU).sin_cos();
            // they sink a little as they fade
            let spark = point(x + cos * far, y + sin * far + 7.0 * age * age);
            self.shine(spark, 4.0, tint, o * (1.0 - age))?;
            self.dot((spark.x, spark.y), 0.0, 0.0, 1.3, tint, o * (1.0 - age))?;
        }
        Ok(())
    }

    fn fireworks(&self, f: &Frame, p: Rect, top: f32, count: u32, o: f32) -> Result<()> {
        for i in 0..count {
            let time = f.now as f32 * 0.55 + i as f32 / count as f32;
            let round = time.floor() as u32;
            // somewhere else every time
            let seed = round.wrapping_mul(31).wrapping_add(i * 977);
            let x = p.x + 30.0 + (p.w - 60.0) * random(seed);
            let y = top + 12.0 + 26.0 * random(seed.wrapping_add(7));
            let tint = [YELLOW, PINK, SKY, PINE, RED][(seed % 5) as usize];
            self.burst((x, y), time.fract(), tint, o)?;
        }
        Ok(())
    }

    // a small snowman in the bottom right of the home page
    fn snowman(&self, f: &Frame, p: Rect, y: f32) -> Result<()> {
        const SNOW: Color = [0.93, 0.95, 0.98, 1.0];
        const SCARF: Color = [0.82, 0.16, 0.18, 1.0];
        const GOLD: Color = [0.90, 0.72, 0.40, 1.0];
        let o = f.opacity * arrive(f.open, LAST.0, LAST.1);
        let at = (p.x + p.w - 38.0, y);
        let block = |x, y, w, h, round, tint| self.block(at, Rect::new(x, y, w, h), round, tint, o);
        let dot = |x, y, r, tint| self.dot(at, x, y, r, tint, o);
        // body and head
        dot(0.0, 25.0, 12.0, SNOW)?;
        dot(0.0, 8.0, 8.5, SNOW)?;
        // hat with a gold band
        block(-6.0, -10.0, 12.0, 10.0, 2.0, COAL)?;
        block(-9.0, -1.0, 18.0, 3.0, 1.5, COAL)?;
        block(-6.0, -4.0, 12.0, 2.5, 0.5, GOLD)?;
        // eyes, nose, scarf and buttons
        dot(-3.0, 6.0, 1.3, COAL)?;
        dot(3.0, 6.0, 1.3, COAL)?;
        block(0.0, 8.5, 8.0, 2.5, 1.2, CARROT)?;
        block(-8.0, 14.0, 16.0, 4.0, 2.0, SCARF)?;
        block(2.0, 16.0, 4.0, 10.0, 2.0, SCARF)?;
        dot(-2.0, 24.0, 1.4, COAL)?;
        dot(-2.0, 30.0, 1.4, COAL)
    }
}
