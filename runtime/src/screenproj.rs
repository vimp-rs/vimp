pub const SCREEN_COORD: u64 = 0x3374_F139_34AF_2850;
pub const BUILD: u32 = 1_794_606_036;
pub const MISS_LIMIT: u32 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Untested,
    Answers,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Health {
    pub state: State,
    pub misses: u32,
}

pub fn in_picture(x: f32, y: f32) -> bool {
    x.is_finite() && y.is_finite() && (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)
}

pub fn judge(h: &mut Health, on: bool, x: f32, y: f32, own_inside: bool) -> bool {
    if h.state == State::Off {
        return false;
    }
    if on && in_picture(x, y) {
        h.state = State::Answers;
        h.misses = 0;
        return true;
    }
    if h.state == State::Answers {
        return !on;
    }
    if own_inside {
        h.misses += 1;
        if h.misses >= MISS_LIMIT {
            h.state = State::Off;
        }
    }
    false
}

pub fn well_inside(on: bool, x: f32, y: f32) -> bool {
    on && x > 0.15 && x < 0.85 && y > 0.15 && y < 0.85
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_at_once_and_trusts_not_on_screen_afterwards() {
        let mut h = Health::default();
        assert!(judge(&mut h, true, 0.5, 0.5, true));
        assert_eq!(h.state, State::Answers);
        assert!(judge(&mut h, false, -1.0, -1.0, true));
        assert_eq!(h.state, State::Answers);
        assert!(!judge(&mut h, true, 3.0, 0.5, true));
        assert_eq!(h.state, State::Answers);
    }

    #[test]
    fn never_answering_gives_up_after_the_miss_limit() {
        let mut h = Health::default();
        for _ in 0..MISS_LIMIT - 1 {
            judge(&mut h, false, -1.0, -1.0, true);
        }
        assert_eq!(h.state, State::Untested);
        assert!(!judge(&mut h, false, -1.0, -1.0, true));
        assert_eq!(h.state, State::Off);
        assert!(!judge(&mut h, true, 0.5, 0.5, true));
        assert_eq!(h.state, State::Off);
    }

    #[test]
    fn uncertain_points_do_not_count_against_the_native() {
        let mut h = Health::default();
        for _ in 0..MISS_LIMIT * 3 {
            judge(&mut h, false, -1.0, -1.0, false);
        }
        assert_eq!(h.state, State::Untested);
        assert_eq!(h.misses, 0);
        for _ in 0..MISS_LIMIT - 1 {
            judge(&mut h, false, -1.0, -1.0, true);
        }
        assert!(judge(&mut h, true, 0.2, 0.9, true));
        assert_eq!(h.misses, 0);
        assert_eq!(h.state, State::Answers);
    }

    #[test]
    fn picture_bounds_and_well_inside_margins() {
        assert!(!in_picture(f32::NAN, 0.5));
        assert!(in_picture(0.0, 1.0));
        assert!(!in_picture(0.5, 1.01));
        assert!(well_inside(true, 0.5, 0.5));
        assert!(!well_inside(true, 0.1, 0.5));
        assert!(!well_inside(false, 0.5, 0.5));
        assert!(!well_inside(true, 0.15, 0.85));
        assert!(!well_inside(true, f32::NAN, 0.5));
    }
}
