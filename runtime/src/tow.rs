pub const NODE_TOW: u8 = 30;
pub const K_OFF_MS: u64 = 500;
pub const K_ASK_MS: u64 = 1000;
pub const K_GIVE_UP_MS: u64 = 12000;
pub const K_HOOK_MS: u64 = 700;
pub const K_HOOK_M: f32 = 10.0;

pub fn write(trailer: u16) -> Vec<u8> {
    vec![trailer as u8, (trailer >> 8) as u8]
}

pub fn read(d: &[u8]) -> Option<u16> {
    if d.len() < 2 {
        return None;
    }
    Some(d[0] as u16 | ((d[1] as u16) << 8))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    None,
    Share,
    Ask,
    Hook,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct In {
    pub truck: u16,
    pub tows: bool,
    pub trailer: u16,
    pub trailer_ours: bool,
    pub said: u16,
    pub said_here: bool,
    pub said_ours: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Driver {
    pub truck: u16,
    pub since: u64,
    pub towed: bool,
    pub gave_up: bool,
    pub off_at: u64,
    pub asked_at: u64,
    pub hooked_at: u64,
}

impl Driver {
    pub fn step(&mut self, i: &In, now: u64, changes: &mut bool, say: &mut u16) -> Do {
        *changes = false;
        if i.truck == 0 {
            return Do::None;
        }
        if i.truck != self.truck {
            *self = Driver::default();
            self.truck = i.truck;
            self.since = now;
        }
        if i.tows {
            self.towed = true;
            self.off_at = 0;
            if !i.trailer_ours {
                if self.asked_at != 0 && now.wrapping_sub(self.asked_at) < K_ASK_MS {
                    return Do::None;
                }
                self.asked_at = if now != 0 { now } else { 1 };
                return if i.trailer != 0 { Do::Ask } else { Do::Share };
            }
            *changes = i.trailer != 0 && i.trailer != i.said;
            *say = i.trailer;
            return Do::None;
        }
        if i.said == 0 {
            return Do::None;
        }
        if !self.towed && !self.gave_up {
            if now.wrapping_sub(self.since) < K_GIVE_UP_MS {
                if !i.said_here {
                    return Do::None;
                }
                if !i.said_ours {
                    if self.asked_at != 0 && now.wrapping_sub(self.asked_at) < K_ASK_MS {
                        return Do::None;
                    }
                    self.asked_at = if now != 0 { now } else { 1 };
                    return Do::Ask;
                }
                if self.hooked_at != 0 && now.wrapping_sub(self.hooked_at) < K_HOOK_MS {
                    return Do::None;
                }
                self.hooked_at = if now != 0 { now } else { 1 };
                return Do::Hook;
            }
            self.gave_up = true;
        }
        if self.off_at == 0 {
            self.off_at = if now != 0 { now } else { 1 };
        }
        if now.wrapping_sub(self.off_at) < K_OFF_MS {
            return Do::None;
        }
        *changes = true;
        *say = 0;
        Do::None
    }

    pub fn left(&mut self) {
        *self = Driver::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_roundtrip() {
        let mut t = 0u16;
        assert_eq!(write(0x0102), vec![2, 1]);
        assert!(read(&write(0x0102)) == Some(0x0102));
        assert!(t == 0);
        assert_eq!(read(&[1]), None);
        t = 0x0102;
        assert!(t == 0x0102);
    }

    #[test]
    fn share_then_say_unhook_and_ask() {
        let mut ch = false;
        let mut say = 9u16;
        let mut d = Driver::default();
        let mut i = In::default();
        assert!(d.step(&i, 1000, &mut ch, &mut say) == Do::None && !ch);
        i.truck = 5;
        assert!(d.step(&i, 1100, &mut ch, &mut say) == Do::None && !ch);
        i.tows = true;
        assert!(d.step(&i, 1200, &mut ch, &mut say) == Do::Share);
        i.trailer_ours = true;
        assert!(d.step(&i, 1300, &mut ch, &mut say) == Do::None && !ch);
        i.trailer = 7;
        assert!(d.step(&i, 1400, &mut ch, &mut say) == Do::None && ch && say == 7);
        i.said = 7;
        i.said_here = true;
        i.said_ours = true;
        assert!(d.step(&i, 1500, &mut ch, &mut say) == Do::None && !ch);
        i.tows = false;
        i.trailer = 0;
        i.trailer_ours = false;
        assert!(d.step(&i, 1600, &mut ch, &mut say) == Do::None && !ch);
        i.tows = true;
        i.trailer = 7;
        i.trailer_ours = true;
        assert!(d.step(&i, 1800, &mut ch, &mut say) == Do::None && !ch);
        i.tows = false;
        i.trailer = 0;
        i.trailer_ours = false;
        let mut hooks = 0;
        let mut off_at = 0u64;
        let mut now = 2000u64;
        while now < 9000 {
            if d.step(&i, now, &mut ch, &mut say) == Do::Hook {
                hooks += 1;
            }
            if ch {
                if off_at == 0 {
                    off_at = now;
                }
                assert_eq!(say, 0);
                i.said = 0;
                i.said_here = false;
                i.said_ours = false;
            }
            now += 200;
        }
        assert!(hooks == 0 && off_at >= 2500 && off_at <= 2700);
        i.tows = true;
        i.trailer = 8;
        let mut asks = 0;
        let mut now = 10000u64;
        while now < 13000 {
            if d.step(&i, now, &mut ch, &mut say) == Do::Ask {
                asks += 1;
            }
            now += 200;
        }
        assert_eq!(asks, 3);
    }

    #[test]
    fn take_other_truck_ask_hook_give_up_and_left() {
        let mut ch = false;
        let mut say = 0u16;
        let mut w = Driver::default();
        let mut n = In::default();
        n.truck = 5;
        n.said = 7;
        assert!(w.step(&n, 1000, &mut ch, &mut say) == Do::None && !ch);
        n.said_here = true;
        assert!(w.step(&n, 1200, &mut ch, &mut say) == Do::Ask);
        assert!(w.step(&n, 1400, &mut ch, &mut say) == Do::None);
        n.said_ours = true;
        assert!(w.step(&n, 1600, &mut ch, &mut say) == Do::Hook);
        assert!(w.step(&n, 1800, &mut ch, &mut say) == Do::None);
        assert!(w.step(&n, 2300, &mut ch, &mut say) == Do::Hook);
        n.tows = true;
        n.trailer = 7;
        n.trailer_ours = true;
        assert!(w.step(&n, 2500, &mut ch, &mut say) == Do::None && !ch);
        let mut g = Driver::default();
        n.tows = false;
        n.trailer = 0;
        n.trailer_ours = false;
        let mut tries = 0;
        let mut off_at = 0u64;
        let mut now = 20000u64;
        while now < 40000 && off_at == 0 {
            if g.step(&n, now, &mut ch, &mut say) == Do::Hook {
                tries += 1;
            }
            if ch {
                off_at = now;
            }
            now += 200;
        }
        assert!((12..=18).contains(&tries) && (32000..=33000).contains(&off_at));
        g.left();
        assert!(g.step(&n, 50000, &mut ch, &mut say) == Do::Hook);
    }
}
