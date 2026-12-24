pub const NODE_GRIME: u8 = 25;
pub const K_BLOODY: u8 = 1;
pub const K_ON_FIRE: u8 = 2;
pub const K_TELLS_FIRE: u8 = 4;
pub const K_WET_STEPS: i32 = 15;
pub const K_SEND_MS: u64 = 500;
pub const K_AGAIN_MS: u64 = 10000;
pub const K_SLACK: f32 = 1.5 / 15.0;
pub const K_FIX_MS: u64 = 1000;
pub const K_BLOOD_TRY_MS: u64 = 5000;
pub const K_BLOOD_TRIES: i32 = 2;
pub const K_FIRE_TRY_MS: u64 = 1500;
pub const K_FIRE_ALONE_MS: u64 = 1500;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct State {
    pub wet: u8,
    pub bloody: bool,
    pub on_fire: bool,
    pub tells_fire: bool,
}

pub fn wet_step(amount: f32) -> u8 {
    if !amount.is_finite() || amount <= 0.0 {
        return 0;
    }
    (amount.min(1.0) * K_WET_STEPS as f32).round() as u8
}

pub fn wet_amount(step: u8) -> f32 {
    (step.min(K_WET_STEPS as u8)) as f32 / K_WET_STEPS as f32
}

pub fn write(s: &State) -> Vec<u8> {
    let flags = (if s.bloody { K_BLOODY } else { 0 })
        | (if s.on_fire { K_ON_FIRE } else { 0 })
        | (if s.tells_fire { K_TELLS_FIRE } else { 0 });
    vec![s.wet.min(K_WET_STEPS as u8), flags]
}

pub fn read(d: &[u8]) -> Option<State> {
    if d.len() < 2 {
        return None;
    }
    Some(State {
        wet: d[0].min(K_WET_STEPS as u8),
        bloody: (d[1] & K_BLOODY) != 0,
        on_fire: (d[1] & K_ON_FIRE) != 0,
        tells_fire: (d[1] & K_TELLS_FIRE) != 0,
    })
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sender {
    pub sent_once: bool,
    pub sent: State,
    pub sent_when: u64,
}

impl Sender {
    pub fn due(&self, now: &State, ms: u64) -> bool {
        if !self.sent_once {
            return true;
        }
        if ms.wrapping_sub(self.sent_when) < K_SEND_MS {
            return false;
        }
        now != &self.sent || ms.wrapping_sub(self.sent_when) >= K_AGAIN_MS
    }

    pub fn done(&mut self, s: &State, ms: u64) {
        self.sent_once = true;
        self.sent = *s;
        self.sent_when = ms;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WetDo {
    None,
    Set,
    Clear,
}

pub fn wet_fix(copy_amount: f32, want: u8) -> WetDo {
    let copy_amount = if copy_amount.is_finite() { copy_amount } else { 0.0 };
    if want == 0 {
        return if copy_amount > K_SLACK { WetDo::Clear } else { WetDo::None };
    }
    if (copy_amount - wet_amount(want)).abs() > K_SLACK {
        WetDo::Set
    } else {
        WetDo::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BloodDo {
    None,
    Apply,
    Clear,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Blood {
    pub want: bool,
    pub clear: bool,
    pub tries: i32,
    pub tried_at: u64,
}

impl Blood {
    pub fn told(&mut self, bloody: bool) {
        if bloody && !self.want {
            self.tries = 0;
            self.tried_at = 0;
            self.clear = false;
        } else if !bloody && self.want {
            self.clear = true;
        }
        self.want = bloody;
    }

    pub fn fresh(&mut self) {
        self.tries = 0;
        self.tried_at = 0;
        self.clear = false;
    }

    pub fn step(&mut self, copy_bloody: bool, ms: u64) -> BloodDo {
        if self.clear {
            self.clear = false;
            return if copy_bloody { BloodDo::Clear } else { BloodDo::None };
        }
        if !self.want || self.tries >= K_BLOOD_TRIES {
            return BloodDo::None;
        }
        if copy_bloody {
            self.tries = K_BLOOD_TRIES;
            return BloodDo::None;
        }
        if self.tried_at != 0 && ms.wrapping_sub(self.tried_at) < K_BLOOD_TRY_MS {
            return BloodDo::None;
        }
        self.tries += 1;
        self.tried_at = if ms != 0 { ms } else { 1 };
        BloodDo::Apply
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FireDo {
    None,
    Light,
    PutOut,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fire {
    pub lit: bool,
    pub lit_at: u64,
    pub alone_at: u64,
}

impl Fire {
    pub fn step(&mut self, player_burns: bool, copy_burns: bool, ms: u64) -> FireDo {
        if player_burns {
            self.alone_at = 0;
            if copy_burns || (self.lit_at != 0 && ms.wrapping_sub(self.lit_at) < K_FIRE_TRY_MS) {
                return FireDo::None;
            }
            self.lit = true;
            self.lit_at = if ms != 0 { ms } else { 1 };
            return FireDo::Light;
        }
        self.lit_at = 0;
        if !copy_burns {
            self.lit = false;
            self.alone_at = 0;
            return FireDo::None;
        }
        if self.alone_at == 0 {
            self.alone_at = if ms != 0 { ms } else { 1 };
        }
        if !self.lit && ms.wrapping_sub(self.alone_at) < K_FIRE_ALONE_MS {
            return FireDo::None;
        }
        self.lit = false;
        self.alone_at = 0;
        FireDo::PutOut
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wet_steps_wire_and_sender() {
        assert!(wet_step(0.0) == 0 && wet_step(-0.4) == 0 && wet_step(f32::NAN) == 0);
        assert!(wet_step(1.0) == K_WET_STEPS as u8 && wet_step(2.5) == K_WET_STEPS as u8);
        assert!(wet_step(0.5) == 8 && wet_step(0.02) == 0);
        let s = State { wet: 7, bloody: true, ..State::default() };
        assert_eq!(read(&write(&s)), Some(s));
        assert_eq!(read(&[3]), None);
        let r = read(&[200, 0xFE]).unwrap();
        assert!(r.wet == K_WET_STEPS as u8 && !r.bloody && r.on_fire && r.tells_fire);
        let mut snd = Sender::default();
        assert!(snd.due(&State::default(), 1000));
        snd.done(&State::default(), 1000);
        assert!(!snd.due(&State::default(), 1200));
        assert!(!snd.due(&State { wet: 3, ..State::default() }, 1200));
        assert!(snd.due(&State { wet: 3, ..State::default() }, 1500));
        assert!(snd.due(&State::default(), 11000));
    }

    #[test]
    fn wet_fix_thresholds() {
        assert_eq!(wet_fix(0.0, 0), WetDo::None);
        assert_eq!(wet_fix(0.5, 0), WetDo::Clear);
        assert_eq!(wet_fix(0.05, 0), WetDo::None);
        assert_eq!(wet_fix(0.0, 15), WetDo::Set);
        assert_eq!(wet_fix(0.95, 15), WetDo::None);
        assert_eq!(wet_fix(1.0, 5), WetDo::Set);
    }

    #[test]
    fn blood_turns_tries_wash_and_fresh_copy() {
        let mut b = Blood::default();
        assert_eq!(b.step(false, 1000), BloodDo::None);
        b.told(true);
        assert_eq!(b.step(false, 1000), BloodDo::Apply);
        assert_eq!(b.step(false, 2000), BloodDo::None);
        assert_eq!(b.step(false, 6000), BloodDo::Apply);
        assert_eq!(b.step(false, 20000), BloodDo::None);
        b.told(true);
        assert_eq!(b.step(false, 30000), BloodDo::None);
        b.told(false);
        assert_eq!(b.step(true, 31000), BloodDo::Clear);
        assert_eq!(b.step(true, 32000), BloodDo::None);
        b.told(true);
        assert_eq!(b.step(true, 33000), BloodDo::None);
        b.fresh();
        assert_eq!(b.step(false, 34000), BloodDo::Apply);
        let mut w = Blood::default();
        w.told(false);
        assert_eq!(w.step(true, 1000), BloodDo::None);
    }

    #[test]
    fn fire_flags_and_timers() {
        let burning = State { wet: 0, bloody: false, on_fire: true, tells_fire: true };
        let r = read(&write(&burning));
        assert!(r == Some(burning) && r != Some(State::default()));
        assert_eq!(read(&[0, K_BLOODY]).map(|s| s.tells_fire), Some(false));
        assert_eq!(write(&State { wet: 4, bloody: true, ..State::default() })[1], K_BLOODY);
        let mut snd = Sender::default();
        snd.done(&State::default(), 1000);
        assert!(snd.due(&burning, 1600));
        let mut f = Fire::default();
        assert_eq!(f.step(true, false, 1000), FireDo::Light);
        assert_eq!(f.step(true, false, 2000), FireDo::None);
        assert_eq!(f.step(true, true, 2100), FireDo::None);
        assert_eq!(f.step(true, false, 2500), FireDo::Light);
        assert_eq!(f.step(false, true, 2600), FireDo::PutOut);
        assert_eq!(f.step(false, false, 2700), FireDo::None);
        assert_eq!(f.step(false, true, 5000), FireDo::None);
        assert_eq!(f.step(false, true, 6400), FireDo::None);
        assert_eq!(f.step(true, true, 6450), FireDo::None);
        assert_eq!(f.step(false, true, 6500), FireDo::None);
        assert_eq!(f.step(false, true, 8000), FireDo::PutOut);
        let mut f = Fire::default();
        assert_eq!(f.step(true, false, 9000), FireDo::Light);
    }
}
