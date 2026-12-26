// someone walks in, leaves a gift by the snowman and walks off again

// seconds for one visit, then they come back
pub const VISIT: f64 = 10.0;
const ARRIVES: f32 = 3.0;
const PUTS_DOWN: f32 = 4.0;
const OPENS: f32 = 4.5;
const LEAVES: f32 = 6.5;
const GONE: f32 = 9.3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    // 0 is outside the left edge, 1 is where they stop
    pub along: f32,
    pub walking: bool,
    pub leaving: bool,
    // None while it has not been put down, 1 once it is on the ground
    pub gift: Option<f32>,
    pub lid: f32,
    pub gift_seen: f32,
    pub talks: bool,
}

pub fn moment(since: f64) -> Moment {
    let t = since.rem_euclid(VISIT) as f32;
    let share = |from: f32, to: f32| ((t - from) / (to - from)).clamp(0.0, 1.0);
    let leaving = t >= LEAVES;
    Moment {
        along: share(0.0, ARRIVES) - share(LEAVES, GONE),
        walking: t < ARRIVES || (leaving && t < GONE),
        leaving,
        gift: (t >= ARRIVES).then(|| share(ARRIVES, PUTS_DOWN)),
        lid: share(OPENS, OPENS + 0.5),
        gift_seen: 1.0 - share(GONE, VISIT as f32),
        talks: (OPENS..LEAVES).contains(&t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_in_gives_and_leaves() {
        let start = moment(0.0);
        assert_eq!((start.along, start.gift), (0.0, None));
        let there = moment(5.0);
        assert_eq!((there.along, there.gift, there.lid), (1.0, Some(1.0), 1.0));
        assert!(there.talks && !there.walking);
        assert_eq!(moment(9.5).along, 0.0);
        assert_eq!(moment(VISIT), start, "and again");
    }
}
