use crate::interp::remainder;

pub const NODE_RIDE: u8 = 28;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spot {
    pub off: [f32; 3],
    pub turn: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Node {
    pub net: u16,
    pub at: Spot,
}

pub fn write(n: &Node) -> Vec<u8> {
    let mut b = vec![0u8; if n.net != 0 { 18 } else { 2 }];
    b[0..2].copy_from_slice(&n.net.to_le_bytes());
    if n.net != 0 {
        for k in 0..3 {
            b[2 + k * 4..6 + k * 4].copy_from_slice(&n.at.off[k].to_le_bytes());
        }
        b[14..18].copy_from_slice(&n.at.turn.to_le_bytes());
    }
    b
}

pub fn read(b: &[u8]) -> Option<Node> {
    if b.len() < 2 {
        return None;
    }
    let net = u16::from_le_bytes(b[0..2].try_into().unwrap());
    if net == 0 {
        return Some(Node::default());
    }
    if b.len() < 18 {
        return None;
    }
    let mut n = Node { net, at: Spot::default() };
    for k in 0..3 {
        let c = f32::from_le_bytes(b[2 + k * 4..6 + k * 4].try_into().unwrap());
        if !c.is_finite() || c.abs() > 40.0 {
            return None;
        }
        n.at.off[k] = c;
    }
    n.at.turn = f32::from_le_bytes(b[14..18].try_into().unwrap());
    if !n.at.turn.is_finite() {
        return None;
    }
    Some(n)
}

pub fn turn_to(from: f32, to: f32) -> f32 {
    remainder(to - from, 6.28318530718)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub look_ms: u32,
    pub fast: f32,
    pub keeps_place: f32,
    pub side: f32,
    pub along: f32,
    pub low: f32,
    pub high: f32,
    pub start_ms: u32,
    pub room: f32,
    pub leaps: f32,
    pub leap_ms: u32,
    pub stands: f32,
    pub stands_ms: u32,
    pub move_m: f32,
    pub turn_rad: f32,
    pub say_ms: u32,
    pub ease_ms: f32,
    pub jump_m: f32,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            look_ms: 100,
            fast: 3.5,
            keeps_place: 1.2,
            side: 3.0,
            along: 8.0,
            low: 0.6,
            high: 5.0,
            start_ms: 300,
            room: 1.0,
            leaps: 5.0,
            leap_ms: 200,
            stands: 0.5,
            stands_ms: 1000,
            move_m: 0.10,
            turn_rad: 0.15,
            say_ms: 200,
            ease_ms: 150.0,
            jump_m: 3.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Look {
    pub net: u16,
    pub at: Spot,
    pub speed: f32,
}

pub fn within(k: &Params, s: &Spot, room: f32) -> bool {
    s.off[0].abs() <= k.side + room
        && s.off[1].abs() <= k.along + room
        && s.off[2] >= k.low - room
        && s.off[2] <= k.high + room
}

pub fn away(k: &Params, s: &Spot) -> f32 {
    let x = s.off[0] / k.side;
    let y = s.off[1] / k.along;
    (x * x + y * y).sqrt()
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ours {
    pub on: u16,
    pub said: Spot,
    pub said_at: u64,
    pub by: u16,
    pub was: Spot,
    pub at: u64,
    pub since: u64,
    pub leap_since: u64,
    pub stand_since: u64,
}

impl Ours {
    pub fn step(&mut self, k: &Params, l: &Look, can: bool, calm: bool, now: u64, n: &mut Node) -> bool {
        let same = l.net != 0 && l.net == self.by && now > self.at;
        let dt = if same { (now - self.at) as f32 / 1000.0 } else { 0.0 };
        let over = if same {
            let dx = l.at.off[0] - self.was.off[0];
            let dy = l.at.off[1] - self.was.off[1];
            let dz = l.at.off[2] - self.was.off[2];
            (dx * dx + dy * dy + dz * dz).sqrt() / dt
        } else {
            0.0
        };
        self.by = l.net;
        self.was = l.at;
        self.at = now;
        if self.on != 0 {
            self.leap_since = if over > k.leaps {
                if self.leap_since != 0 { self.leap_since } else { now }
            } else {
                0
            };
            self.stand_since = if l.speed < k.stands {
                if self.stand_since != 0 { self.stand_since } else { now }
            } else {
                0
            };
            let off = !can
                || l.net != self.on
                || !within(k, &l.at, k.room)
                || (self.leap_since != 0 && now - self.leap_since >= k.leap_ms as u64)
                || (self.stand_since != 0 && now - self.stand_since >= k.stands_ms as u64);
            if off {
                let seen = self.at;
                let by = l.net;
                let was = l.at;
                *self = Ours::default();
                self.by = by;
                self.was = was;
                self.at = seen;
                *n = Node::default();
                return true;
            }
            let dx = l.at.off[0] - self.said.off[0];
            let dy = l.at.off[1] - self.said.off[1];
            let dz = l.at.off[2] - self.said.off[2];
            let moved = (dx * dx + dy * dy + dz * dz).sqrt();
            if now.wrapping_sub(self.said_at) < k.say_ms as u64
                || (moved < k.move_m && turn_to(self.said.turn, l.at.turn).abs() < k.turn_rad)
            {
                return false;
            }
        } else {
            let rides = same && can && calm && l.speed >= k.fast && over <= k.keeps_place && within(k, &l.at, 0.0);
            if !rides {
                self.since = 0;
                return false;
            }
            if self.since == 0 {
                self.since = now;
            }
            if now - self.since < k.start_ms as u64 {
                return false;
            }
            self.on = l.net;
        }
        self.said = l.at;
        self.said_at = now;
        n.net = self.on;
        n.at = self.said;
        true
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Copy {
    pub at: Spot,
    pub placed: bool,
}

impl Copy {
    pub fn start(&mut self, k: &Params, here: &Spot, to: &Spot) {
        let dx = to.off[0] - here.off[0];
        let dy = to.off[1] - here.off[1];
        let dz = to.off[2] - here.off[2];
        let d = (dx * dx + dy * dy + dz * dz).sqrt();
        self.at = if d <= k.jump_m { *here } else { *to };
        self.placed = true;
    }

    pub fn step(&mut self, k: &Params, to: &Spot, dt_ms: f32) -> bool {
        let dx = to.off[0] - self.at.off[0];
        let dy = to.off[1] - self.at.off[1];
        let dz = to.off[2] - self.at.off[2];
        let d = (dx * dx + dy * dy + dz * dz).sqrt();
        let t = turn_to(self.at.turn, to.turn);
        if d < 0.005 && t.abs() < 0.01 {
            return false;
        }
        let f = if d > k.jump_m {
            1.0
        } else {
            1.0 - (-(dt_ms.max(0.0)) / k.ease_ms).exp()
        };
        for i in 0..3 {
            self.at.off[i] += (to.off[i] - self.at.off[i]) * f;
        }
        self.at.turn += t * f;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(net: u16, x: f32, y: f32, z: f32, speed: f32) -> Look {
        Look { net, at: Spot { off: [x, y, z], turn: 0.0 }, speed }
    }

    fn run(
        o: &mut Ours,
        k: &Params,
        mut l: Look,
        v: f32,
        can: bool,
        calm: bool,
        t: &mut u64,
        ms: u64,
        n: &mut Node,
    ) -> i32 {
        let mut sent = 0;
        let end = *t + ms;
        while *t < end {
            let mut m = Node::default();
            if o.step(k, &l, can, calm, *t, &mut m) {
                sent += 1;
                *n = m;
            }
            l.at.off[1] += v * k.look_ms as f32 / 1000.0;
            *t += k.look_ms as u64;
        }
        sent
    }

    #[test]
    fn node_wire_layout_and_bounds() {
        let n = Node { net: 0x0102, at: Spot { off: [0.0, 1.0, 0.0], turn: -2.0 } };
        let mut b = write(&n);
        assert_eq!(b.len(), 18);
        assert_eq!(b[0], 2);
        assert_eq!(b[1], 1);
        assert_eq!(b[8], 0x80);
        assert_eq!(b[9], 0x3F);
        assert_eq!(b[17], 0xC0);
        let m = read(&b).unwrap();
        assert_eq!(m.net, n.net);
        assert_eq!(m.at.off[1], 1.0);
        assert_eq!(m.at.turn, -2.0);
        b.push(9);
        assert!(read(&b).is_some());
        b.truncate(17);
        assert!(read(&b).is_none());
        assert_eq!(write(&Node::default()).len(), 2);
        let off = read(&[0, 0]).unwrap();
        assert_eq!(off.net, 0);
        assert!(read(&[0]).is_none());
        let mut far = n;
        far.at.off[0] = 41.0;
        assert!(read(&write(&far)).is_none());
        let mut nan = n;
        nan.at.off[0] = f32::NAN;
        assert!(read(&write(&nan)).is_none());
    }

    #[test]
    fn riding_starts_after_hold_reports_moves_and_stops() {
        let k = Params::default();
        let mut o = Ours::default();
        let mut n = Node::default();
        let mut t = 1000;
        assert_eq!(run(&mut o, &k, look(7, 0.0, -2.0, 1.2, 0.0), 0.0, true, true, &mut t, 2000, &mut n), 0);
        assert_eq!(run(&mut o, &k, look(7, 0.0, -2.0, 1.2, 20.0), 0.0, true, true, &mut t, 5000, &mut n), 1);
        assert_eq!(n.net, 7);
        assert_eq!(n.at.off[1], -2.0);
        let walked = run(&mut o, &k, look(7, 0.0, -2.0, 1.2, 20.0), 1.0, true, true, &mut t, 2000, &mut n);
        assert!((8..=10).contains(&walked), "walked {walked}");
        assert!(n.at.off[1] > -0.4);
        assert!(run(&mut o, &k, look(7, 0.0, 0.0, 1.2, 0.1), 0.0, true, true, &mut t, 900, &mut n) <= 1);
        assert_eq!(o.on, 7);
        assert_eq!(run(&mut o, &k, look(7, 0.0, 0.0, 1.2, 0.1), 0.0, true, true, &mut t, 400, &mut n), 1);
        assert_eq!(n.net, 0);
        assert_eq!(o.on, 0);
    }

    #[test]
    fn leaving_vehicle_or_jumping_off_is_told_at_once() {
        let k = Params::default();
        for how in 0..3 {
            let mut o = Ours::default();
            let mut n = Node::default();
            let mut t = 1000;
            assert_eq!(run(&mut o, &k, look(7, 0.0, -2.0, 1.2, 20.0), 0.0, true, true, &mut t, 1000, &mut n), 1);
            let off = if how == 0 {
                run(&mut o, &k, look(7, 0.0, -2.0, 1.2, 20.0), 0.0, false, true, &mut t, 100, &mut n)
            } else if how == 1 {
                run(&mut o, &k, look(0, 0.0, 0.0, 0.0, 0.0), 0.0, true, true, &mut t, 100, &mut n)
            } else {
                run(&mut o, &k, look(7, 0.0, -2.0, 1.2, 20.0), -9.0, true, true, &mut t, 500, &mut n)
            };
            assert!(off >= 1);
            assert_eq!(o.on, 0);
            assert_eq!(n.net, 0);
        }
    }

    #[test]
    fn not_riding_cases_and_switching_vehicles() {
        let k = Params::default();
        let mut o = Ours::default();
        let mut n = Node::default();
        let mut t = 1000;
        assert_eq!(run(&mut o, &k, look(7, 1.5, 0.0, 1.0, 5.0), 0.0, true, false, &mut t, 3000, &mut n), 0);
        assert_eq!(run(&mut o, &k, look(7, 1.5, 0.0, 1.0, 3.6), -1.8, true, true, &mut t, 3000, &mut n), 0);
        assert_eq!(run(&mut o, &k, look(7, 1.5, 7.0, 1.0, 10.0), -10.0, true, true, &mut t, 1500, &mut n), 0);
        assert_eq!(run(&mut o, &k, look(7, 1.5, 0.0, 0.4, 10.0), 0.0, true, true, &mut t, 3000, &mut n), 0);
        assert_eq!(run(&mut o, &k, look(7, 0.0, 9.0, 1.2, 10.0), 0.0, true, true, &mut t, 3000, &mut n), 0);
        assert_eq!(run(&mut o, &k, look(7, 0.0, 0.0, 2.0, 10.0), 0.0, true, true, &mut t, 1000, &mut n), 1);
        assert_eq!(n.net, 7);
        assert_eq!(run(&mut o, &k, look(8, 0.0, 0.0, 2.0, 10.0), 0.0, true, true, &mut t, 1000, &mut n), 2);
        assert_eq!(n.net, 8);
    }

    #[test]
    fn copy_starts_here_or_jumps_and_eases_short_way() {
        let k = Params::default();
        let mut c = Copy::default();
        let here = Spot::default();
        let mut to = Spot { off: [0.0, 1.0, 0.0], turn: 3.1 };
        let mut here = here;
        here.turn = -3.1;
        c.start(&k, &here, &to);
        assert!(c.placed);
        assert_eq!(c.at.off[1], 0.0);
        assert!(c.step(&k, &to, 16.0));
        assert!(c.at.off[1] > 0.05 && c.at.off[1] < 0.2 && c.at.turn < -3.1);
        for _ in 0..60 {
            c.step(&k, &to, 16.0);
        }
        assert!(!c.step(&k, &to, 16.0));
        assert!((c.at.off[1] - 1.0).abs() < 0.01);
        to.off[1] = 5.0;
        assert!(c.step(&k, &to, 16.0));
        assert_eq!(c.at.off[1], 5.0);
        let mut far = Copy::default();
        far.start(&k, &here, &to);
        assert_eq!(far.at.off[1], 5.0);
    }
}
