pub const KIND_HELLO_PROPS: u8 = 72;
pub const KIND_PROP_SET: u8 = 73;
pub const KIND_PROP_GONE: u8 = 74;
pub const HIDDEN: u8 = 1;
pub const NO_COLLISION: u8 = 2;
pub const K_HELD_BIT: u8 = 4;
pub const KNOWS_HELD: u8 = 1;
pub const K_BODY: usize = 35;
pub const K_HELD_BODY: usize = K_BODY + 32;

#[derive(Debug, Clone, Copy, Default)]
pub struct Held {
    pub net: u16,
    pub bone: i32,
    pub off: [f32; 3],
    pub rot: [f32; 3],
    pub bits: u8,
    pub order: u8,
}

impl PartialEq for Held {
    fn eq(&self, o: &Self) -> bool {
        self.net == o.net
            && (self.net == 0
                || (self.bone == o.bone
                    && self.bits == o.bits
                    && self.order == o.order
                    && self.off.iter().zip(o.off.iter()).all(|(a, b)| a.to_bits() == b.to_bits())
                    && self.rot.iter().zip(o.rot.iter()).all(|(a, b)| a.to_bits() == b.to_bits())))
    }
}

impl Held {
    pub fn finite(&self) -> bool {
        (0..3).all(|i| self.off[i].is_finite() && self.rot[i].is_finite())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Prop {
    pub owner: u16,
    pub id: u16,
    pub flags: u8,
    pub model: u64,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub held: Held,
}

pub fn write_set(p: &Prop) -> Vec<u8> {
    let mut b = vec![0u8; if p.held.net != 0 { K_HELD_BODY } else { K_BODY }];
    b[0..2].copy_from_slice(&p.id.to_le_bytes());
    b[2] = if p.held.net != 0 { p.flags | K_HELD_BIT } else { p.flags & !K_HELD_BIT };
    b[3..11].copy_from_slice(&p.model.to_le_bytes());
    for k in 0..3 {
        b[11 + k * 4..15 + k * 4].copy_from_slice(&p.pos[k].to_le_bytes());
        b[23 + k * 4..27 + k * 4].copy_from_slice(&p.rot[k].to_le_bytes());
    }
    if p.held.net != 0 {
        b[35..37].copy_from_slice(&p.held.net.to_le_bytes());
        b[37..41].copy_from_slice(&p.held.bone.to_le_bytes());
        for k in 0..3 {
            b[41 + k * 4..45 + k * 4].copy_from_slice(&p.held.off[k].to_le_bytes());
            b[53 + k * 4..57 + k * 4].copy_from_slice(&p.held.rot[k].to_le_bytes());
        }
        b[65] = p.held.bits;
        b[66] = p.held.order;
    }
    b
}

pub fn write_gone(id: u16) -> Vec<u8> {
    vec![(id & 0xFF) as u8, (id >> 8) as u8]
}

pub fn read_shown(b: &[u8], p: &mut Prop) -> bool {
    if b.len() < 2 + K_BODY {
        return false;
    }
    p.owner = u16::from_le_bytes(b[0..2].try_into().unwrap());
    p.id = u16::from_le_bytes(b[2..4].try_into().unwrap());
    p.flags = b[4] & !K_HELD_BIT;
    p.model = u64::from_le_bytes(b[5..13].try_into().unwrap());
    for k in 0..3 {
        p.pos[k] = f32::from_le_bytes(b[13 + k * 4..17 + k * 4].try_into().unwrap());
        p.rot[k] = f32::from_le_bytes(b[25 + k * 4..29 + k * 4].try_into().unwrap());
    }
    p.held = Held::default();
    if (b[4] & K_HELD_BIT) != 0 {
        if b.len() < 2 + K_HELD_BODY {
            return false;
        }
        p.held.net = u16::from_le_bytes(b[37..39].try_into().unwrap());
        p.held.bone = i32::from_le_bytes(b[39..43].try_into().unwrap());
        for k in 0..3 {
            p.held.off[k] = f32::from_le_bytes(b[43 + k * 4..47 + k * 4].try_into().unwrap());
            p.held.rot[k] = f32::from_le_bytes(b[55 + k * 4..59 + k * 4].try_into().unwrap());
        }
        p.held.bits = b[67];
        p.held.order = b[68];
        if p.held.net == 0 || !p.held.finite() {
            return false;
        }
    }
    for i in 0..3 {
        if !p.pos[i].is_finite() || !p.rot[i].is_finite() {
            return false;
        }
    }
    p.model != 0
}

pub fn read_hidden(b: &[u8]) -> Option<(u16, u16)> {
    if b.len() < 4 {
        return None;
    }
    let owner = u16::from_le_bytes(b[0..2].try_into().unwrap());
    let id = u16::from_le_bytes(b[2..4].try_into().unwrap());
    Some((owner, id))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub settle_ms: u32,
    pub move_ms: u32,
    pub again_ms: u32,
    pub move_m: f32,
    pub turn_rad: f32,
    pub reach_m: f32,
    pub per_s: f32,
    pub glide_ms: f32,
    pub jump_m: f32,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            settle_ms: 300,
            move_ms: 100,
            again_ms: 5000,
            move_m: 0.03,
            turn_rad: 0.02,
            reach_m: 250.0,
            per_s: 20.0,
            glide_ms: 120.0,
            jump_m: 5.0,
        }
    }
}

pub fn turn(from: f32, to: f32) -> f32 {
    crate::interp::remainder(to - from, 6.283_185_307_18)
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Look {
    pub exists: bool,
    pub attached: bool,
    pub held: Held,
    pub flags: u8,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub dist: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Nothing,
    SaySet,
    SayGone,
    Forget,
    SayGoneForget,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Own {
    pub said: Prop,
    pub shared: bool,
    pub made_at: u64,
    pub said_at: u64,
    pub not_before: u64,
}

impl Own {
    pub fn moved(k: &Params, a: &Prop, l: &Look) -> bool {
        if a.flags != l.flags || a.held != l.held {
            return true;
        }
        if l.held.net != 0 {
            return false;
        }
        for i in 0..3 {
            if (a.pos[i] - l.pos[i]).abs() > k.move_m || turn(a.rot[i], l.rot[i]).abs() > k.turn_rad {
                return true;
            }
        }
        false
    }

    pub fn step(&mut self, k: &Params, l: &Look, active: bool, room: bool, budget: &mut f32, now: u64) -> Act {
        if !l.exists {
            return if self.shared { Act::SayGoneForget } else { Act::Forget };
        }
        if !active {
            return Act::Nothing;
        }
        if l.attached && l.held.net == 0 {
            if !self.shared {
                return Act::Nothing;
            }
            self.shared = false;
            return Act::SayGone;
        }
        if now < self.made_at.wrapping_add(k.settle_ms as u64) || *budget < 1.0 {
            return Act::Nothing;
        }
        let blocked = if self.shared {
            now < self.said_at.wrapping_add(k.move_ms as u64) || !Self::moved(k, &self.said, l)
        } else {
            now < self.not_before || !room || l.dist > k.reach_m
        };
        if blocked {
            return Act::Nothing;
        }
        *budget -= 1.0;
        self.shared = true;
        self.said_at = now;
        self.said.flags = l.flags;
        self.said.held = l.held;
        self.said.pos = l.pos;
        self.said.rot = l.rot;
        Act::SaySet
    }

    pub fn refused(&mut self, k: &Params, now: u64) {
        self.shared = false;
        self.not_before = now.wrapping_add(k.again_ms as u64);
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Glide {
    pub from: [f32; 6],
    pub to: [f32; 6],
    pub at: u64,
    pub going: bool,
}

impl Glide {
    pub fn place(&mut self, p: &Prop) {
        self.to[0..3].copy_from_slice(&p.pos);
        self.to[3..6].copy_from_slice(&p.rot);
        self.from = self.to;
        self.going = true;
        self.at = 0;
    }

    pub fn move_to(&mut self, k: &Params, p: &Prop, now: u64) {
        let (cur, _) = self.read(k, now);
        let dx = p.pos[0] - cur[0];
        let dy = p.pos[1] - cur[1];
        let dz = p.pos[2] - cur[2];
        let d = (dx * dx + dy * dy + dz * dz).sqrt();
        if !(d <= k.jump_m) {
            self.place(p);
            return;
        }
        self.from = cur;
        self.to[0..3].copy_from_slice(&p.pos);
        for i in 0..3 {
            self.to[3 + i] = self.from[3 + i] + turn(self.from[3 + i], p.rot[i]);
        }
        self.at = now;
        self.going = true;
    }

    pub fn read(&self, k: &Params, now: u64) -> ([f32; 6], bool) {
        let t = if self.at != 0 && now < self.at + k.glide_ms as u64 {
            (now - self.at) as f32 / k.glide_ms
        } else {
            1.0
        };
        let mut out = [0.0f32; 6];
        for i in 0..6 {
            out[i] = if t >= 1.0 {
                self.to[i]
            } else {
                self.from[i] + (self.to[i] - self.from[i]) * t
            };
        }
        (out, t >= 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32) -> Look {
        let mut l = Look::default();
        l.exists = true;
        l.pos[0] = x;
        l
    }

    fn made_at(t: u64) -> Own {
        let mut o = Own::default();
        o.said.id = 7;
        o.said.model = 0xABCD;
        o.made_at = t;
        o
    }

    #[test]
    fn set_bytes_and_parsers() {
        let p = Prop {
            id: 0x0102,
            flags: NO_COLLISION,
            model: 0x1122_3344_5566_7788,
            pos: [1.0, 0.0, 0.0],
            rot: [0.0, 0.0, -2.0],
            ..Default::default()
        };
        let b = write_set(&p);
        assert!(b.len() == 35 && b[0] == 2 && b[1] == 1 && b[2] == 2 && b[3] == 0x88 && b[10] == 0x11);
        assert!(b[13] == 0x80 && b[14] == 0x3F && b[33] == 0x00 && b[34] == 0xC0);
        let mut s = vec![5, 0];
        s.extend_from_slice(&b);
        let mut q = Prop::default();
        assert!(read_shown(&s, &mut q));
        assert!(q.owner == 5
            && q.id == p.id
            && q.flags == 2
            && q.model == p.model
            && q.pos[0] == 1.0
            && q.rot[2] == -2.0);
        s.pop();
        assert!(!read_shown(&s, &mut q));
        s.push(0xFF);
        let n = s.len();
        s[n - 2] = 0xFF;
        assert!(!read_shown(&s, &mut q));
        assert_eq!(read_hidden(&[5, 0, 7, 1]), Some((5, 0x0107)));
        assert_eq!(read_hidden(&[5, 0, 7]), None);
        assert_eq!(write_gone(0x0107), vec![7, 1]);
    }

    #[test]
    fn held_bytes_and_validation() {
        let mut p = Prop {
            id: 0x0102,
            flags: NO_COLLISION,
            model: 0x1122_3344_5566_7788,
            ..Default::default()
        };
        p.held.net = 0x0304;
        p.held.bone = -2;
        p.held.off[0] = 1.0;
        p.held.rot[2] = -2.0;
        p.held.bits = 5;
        p.held.order = 2;
        let b = write_set(&p);
        assert!(b.len() == 67 && b[2] == 6 && b[35] == 4 && b[36] == 3 && b[37] == 0xFE && b[40] == 0xFF);
        assert!(b[43] == 0x80 && b[44] == 0x3F && b[63] == 0 && b[64] == 0xC0 && b[65] == 5 && b[66] == 2);
        let mut s = vec![5, 0];
        s.extend_from_slice(&b);
        let mut q = Prop::default();
        assert!(read_shown(&s, &mut q) && q.held == p.held && q.flags == NO_COLLISION);
        s[37] = 0;
        s[38] = 0;
        assert!(!read_shown(&s, &mut q));
        s[37] = 4;
        s.pop();
        assert!(!read_shown(&s, &mut q));
    }

    #[test]
    fn own_settle_move_attach_and_gone() {
        let k = Params::default();
        let mut budget = 1000.0f32;
        let mut o = made_at(1000);
        assert_eq!(o.step(&k, &at(0.0), true, true, &mut budget, 1100), Act::Nothing);
        assert_eq!(o.step(&k, &at(0.0), false, true, &mut budget, 1400), Act::Nothing);
        assert_eq!(o.step(&k, &at(1.0), true, true, &mut budget, 1400), Act::SaySet);
        assert_eq!(o.said.pos[0], 1.0);
        assert_eq!(o.step(&k, &at(1.01), true, true, &mut budget, 2000), Act::Nothing);
        assert_eq!(o.step(&k, &at(2.0), true, true, &mut budget, 2000), Act::SaySet);
        assert_eq!(o.step(&k, &at(3.0), true, true, &mut budget, 2050), Act::Nothing);
        assert_eq!(o.step(&k, &at(3.0), true, true, &mut budget, 2100), Act::SaySet);
        let mut l = at(3.0);
        l.flags = HIDDEN;
        assert_eq!(o.step(&k, &l, true, true, &mut budget, 2200), Act::SaySet);
        assert_eq!(o.said.flags, HIDDEN);
        assert_eq!(o.step(&k, &Look::default(), true, true, &mut budget, 2300), Act::SayGoneForget);

        let mut o = made_at(1000);
        let mut l = at(0.0);
        l.attached = true;
        assert_eq!(o.step(&k, &l, true, true, &mut budget, 1200), Act::Nothing);
        assert_eq!(o.step(&k, &l, true, true, &mut budget, 5000), Act::Nothing);
        assert_eq!(o.step(&k, &at(4.0), true, true, &mut budget, 6000), Act::SaySet);
        assert_eq!(o.step(&k, &l, true, true, &mut budget, 7000), Act::SayGone);
        assert!(!o.shared);
        assert_eq!(o.step(&k, &l, true, true, &mut budget, 7100), Act::Nothing);
        assert_eq!(o.step(&k, &Look::default(), true, true, &mut budget, 7200), Act::Forget);
    }

    #[test]
    fn own_held_limits_and_refusal() {
        let k = Params::default();
        let mut budget = 1000.0f32;
        let mut o = made_at(1000);
        let mut l = at(0.0);
        l.attached = true;
        l.held.net = 3;
        assert_eq!(o.step(&k, &l, true, true, &mut budget, 1200), Act::Nothing);
        assert_eq!(o.step(&k, &l, true, true, &mut budget, 1300), Act::SaySet);
        assert_eq!(o.said.held.net, 3);
        l.pos[0] = 50.0;
        assert_eq!(o.step(&k, &l, true, true, &mut budget, 2000), Act::Nothing);
        l.held.bone = 9;
        assert_eq!(o.step(&k, &l, true, true, &mut budget, 2100), Act::SaySet);
        assert_eq!(o.said.held.bone, 9);
        assert_eq!(o.step(&k, &at(50.0), true, true, &mut budget, 2200), Act::SaySet);
        assert!(o.said.held.net == 0 && o.said.pos[0] == 50.0);
        l.held.net = 0;
        assert_eq!(o.step(&k, &l, true, true, &mut budget, 2300), Act::SayGone);

        let mut o = made_at(0);
        assert_eq!(o.step(&k, &at(0.0), true, false, &mut budget, 1000), Act::Nothing);
        let mut far = at(0.0);
        far.dist = 251.0;
        assert_eq!(o.step(&k, &far, true, true, &mut budget, 1000), Act::Nothing);
        assert_eq!(o.step(&k, &at(0.0), true, true, &mut budget, 1000), Act::SaySet);
        o.refused(&k, 1100);
        assert_eq!(o.step(&k, &at(0.0), true, true, &mut budget, 5000), Act::Nothing);
        assert_eq!(o.step(&k, &at(0.0), true, true, &mut budget, 6100), Act::SaySet);
        far.pos[0] = 300.0;
        assert_eq!(o.step(&k, &far, true, false, &mut budget, 7000), Act::SaySet);
        let mut none = 0.5f32;
        assert_eq!(o.step(&k, &at(9.0), true, true, &mut none, 8000), Act::Nothing);
        assert_eq!(none, 0.5);
        none = 1.5;
        assert_eq!(o.step(&k, &at(9.0), true, true, &mut none, 8000), Act::SaySet);
        assert_eq!(none, 0.5);
    }

    #[test]
    fn glide_short_way_and_jump() {
        let k = Params::default();
        let mut g = Glide::default();
        let mut p = Prop::default();
        p.rot[2] = 3.1;
        g.place(&p);
        let (v, done) = g.read(&k, 1000);
        assert!(done && v[0] == 0.0);
        p.pos[0] = 1.0;
        p.rot[2] = -3.1;
        g.move_to(&k, &p, 1000);
        let (v, done) = g.read(&k, 1060);
        assert!(!done && (v[0] - 0.5).abs() < 1e-3 && (v[5] - 3.14159).abs() < 1e-2);
        p.pos[0] = 2.0;
        g.move_to(&k, &p, 1060);
        let (v, done) = g.read(&k, 1060);
        assert!(!done && (v[0] - 0.5).abs() < 1e-3);
        let (v, done) = g.read(&k, 1180);
        assert!(done && v[0] == 2.0);
        p.pos[0] = 50.0;
        g.move_to(&k, &p, 1200);
        let (v, done) = g.read(&k, 1200);
        assert!(done && v[0] == 50.0);
    }
}
