pub const NODE_INDOORS: u8 = 29;
pub const K_SETTLE_MS: u64 = 300;
pub const K_WRONG_MS: u64 = 1000;
pub const K_TRY_MS: u64 = 2000;
pub const K_TRIES: i32 = 3;

pub fn write(room: u32) -> Vec<u8> {
    room.to_le_bytes().to_vec()
}

pub fn read(d: &[u8]) -> Option<u32> {
    if d.len() < 4 {
        return None;
    }
    Some(u32::from_le_bytes([d[0], d[1], d[2], d[3]]))
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sender {
    pub said: bool,
    pub sent: u32,
    pub seen: u32,
    pub since: u64,
}

impl Sender {
    pub fn step(&mut self, room: u32, now: u64) -> bool {
        if self.since == 0 || room != self.seen {
            self.seen = room;
            self.since = if now != 0 { now } else { 1 };
        }
        if (self.said && room == self.sent) || now.wrapping_sub(self.since) < K_SETTLE_MS {
            return false;
        }
        self.said = true;
        self.sent = room;
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    None,
    PutIn,
    PutOut,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Copy {
    pub want: u32,
    pub wrong_at: u64,
    pub tried_at: u64,
    pub tries: i32,
}

impl Copy {
    pub fn told(&mut self, room: u32) {
        if room == self.want {
            return;
        }
        self.want = room;
        self.wrong_at = 0;
        self.tried_at = 0;
        self.tries = 0;
    }

    pub fn step(&mut self, have: u32, interior: bool, now: u64) -> Do {
        let right = self.want == have || (self.want != 0 && have != 0);
        if right {
            self.wrong_at = 0;
            if self.want == have {
                self.tries = 0;
            }
            return Do::None;
        }
        if self.wrong_at == 0 {
            self.wrong_at = if now != 0 { now } else { 1 };
        }
        if now.wrapping_sub(self.wrong_at) < K_WRONG_MS
            || self.tries >= K_TRIES
            || (self.tried_at != 0 && now.wrapping_sub(self.tried_at) < K_TRY_MS)
        {
            return Do::None;
        }
        if if self.want != 0 { !interior } else { interior } {
            return Do::None;
        }
        self.tries += 1;
        self.tried_at = if now != 0 { now } else { 1 };
        if self.want != 0 {
            Do::PutIn
        } else {
            Do::PutOut
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_and_sender_settle() {
        assert_eq!(read(&write(0xF1E2_D3C4)), Some(0xF1E2_D3C4));
        assert_eq!(write(0xF1E2_D3C4), vec![0xC4, 0xD3, 0xE2, 0xF1]);
        assert_eq!(read(&[1, 2, 3]), None);
        let mut s = Sender::default();
        assert!(!s.step(0, 1000) && s.step(0, 1300) && !s.step(0, 5000));
        let mut said = 0;
        let mut t = 6000u64;
        while t < 8000 {
            if s.step(if (t / 100) % 2 != 0 { 7 } else { 0 }, t) {
                said += 1;
            }
            t += 100;
        }
        assert_eq!(said, 0);
        let mut t = 8000u64;
        while t < 9000 {
            if s.step(7, t) {
                said += 1;
            }
            t += 100;
        }
        assert!(said == 1 && s.sent == 7);
    }

    #[test]
    fn copy_put_in_limits_interior_and_out() {
        let mut c = Copy::default();
        assert_eq!(c.step(0, false, 1000), Do::None);
        c.told(7);
        assert_eq!(c.step(0, true, 2000), Do::None);
        assert!(c.step(7, true, 2500) == Do::None && c.wrong_at == 0);
        let mut inn = 0;
        let mut t = 3000u64;
        while t < 20000 {
            if c.step(0, true, t) == Do::PutIn {
                inn += 1;
            }
            t += 100;
        }
        assert_eq!(inn, K_TRIES);
        c.told(8);
        let mut t = 20000u64;
        while t < 25000 {
            assert_eq!(c.step(7, true, t), Do::None);
            t += 100;
        }
        let mut d = Copy::default();
        d.told(7);
        let mut t = 1000u64;
        while t < 9000 {
            d.step(0, false, t);
            t += 100;
        }
        assert_eq!(d.tries, 0);
        assert_eq!(d.step(0, true, 9100), Do::PutIn);
        d.told(0);
        let mut t = 10000u64;
        while t < 15000 {
            assert_eq!(d.step(7, true, t), Do::None);
            t += 100;
        }
        assert_eq!(d.step(7, false, 15100), Do::PutOut);
        assert_eq!(d.step(0, false, 15200), Do::None);
    }
}
