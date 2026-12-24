pub const K_OLD_SIZE: usize = 28;
pub const K_SIZE: usize = 40;
pub const K_MEASURE_MS: u64 = 150;
pub const K_GRAVITY_MIN: f32 = -20.0;
pub const K_MAX_SPEED: f32 = 250.0;
pub const K_FLY_MAX_MS: u64 = 8000;
pub const K_REST_MAX_MS: u64 = 15000;
pub const K_BOOM_RADIUS: f32 = 6.0;
pub const K_REST_ABOVE: f32 = 0.05;
pub const K_RELEASE_MAX_MS: u64 = 900;
pub const K_THROW_MS: u64 = 1400;
pub const K_MAX_FLIGHTS: usize = 8;

pub fn throw_holds(since_ms: u64, standing: bool) -> bool {
    since_ms < if standing { K_THROW_MS } else { K_RELEASE_MAX_MS }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Launch {
    pub weapon: u32,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub model: u64,
    pub az: f32,
}

pub fn encode(l: &Launch) -> Vec<u8> {
    let mut d = vec![0u8; K_SIZE];
    d[0..4].copy_from_slice(&l.weapon.to_le_bytes());
    for k in 0..3 {
        d[4 + k * 4..8 + k * 4].copy_from_slice(&l.pos[k].to_le_bytes());
        d[16 + k * 4..20 + k * 4].copy_from_slice(&l.vel[k].to_le_bytes());
    }
    d[28..36].copy_from_slice(&l.model.to_le_bytes());
    d[36..40].copy_from_slice(&l.az.to_le_bytes());
    d
}

pub fn decode(d: &[u8]) -> Option<Launch> {
    if d.len() < K_SIZE {
        return None;
    }
    let mut l = Launch::default();
    l.weapon = u32::from_le_bytes([d[0], d[1], d[2], d[3]]);
    for k in 0..3 {
        l.pos[k] = f32::from_le_bytes([d[4 + k * 4], d[5 + k * 4], d[6 + k * 4], d[7 + k * 4]]);
        l.vel[k] = f32::from_le_bytes([d[16 + k * 4], d[17 + k * 4], d[18 + k * 4], d[19 + k * 4]]);
    }
    l.model = u64::from_le_bytes([d[28], d[29], d[30], d[31], d[32], d[33], d[34], d[35]]);
    l.az = f32::from_le_bytes([d[36], d[37], d[38], d[39]]);
    if l.pos.iter().any(|v| !v.is_finite()) || l.vel.iter().any(|v| !v.is_finite()) {
        return None;
    }
    if !l.az.is_finite() || l.az > 0.0 || l.az < K_GRAVITY_MIN {
        return None;
    }
    let speed = (l.vel[0] * l.vel[0] + l.vel[1] * l.vel[1] + l.vel[2] * l.vel[2]).sqrt();
    if speed > K_MAX_SPEED {
        return None;
    }
    if l.model == 0 {
        return None;
    }
    Some(l)
}

pub fn gravity_from(vz0: f32, vz1: f32, dt_ms: u64) -> f32 {
    if dt_ms == 0 {
        return 0.0;
    }
    let a = (vz1 - vz0) * 1000.0 / dt_ms as f32;
    if !a.is_finite() || a > 0.0 {
        return 0.0;
    }
    if a < K_GRAVITY_MIN {
        K_GRAVITY_MIN
    } else {
        a
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Measure {
    pub on: bool,
    pub at: u64,
    pub vz0: f32,
    pub l: Launch,
}

impl Measure {
    pub fn start(&mut self, launch: &Launch, now: u64) {
        self.on = true;
        self.at = now;
        self.l = *launch;
        self.vz0 = launch.vel[2];
    }

    pub fn due(&self, now: u64) -> bool {
        self.on && now.wrapping_sub(self.at) >= K_MEASURE_MS
    }

    pub fn finish(&mut self, alive: bool, vz1: f32, now: u64) -> Launch {
        self.on = false;
        self.l.az = if alive { gravity_from(self.vz0, vz1, now.wrapping_sub(self.at)) } else { 0.0 };
        self.l
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Flight {
    pub l: Launch,
    pub start: u64,
    pub wait: u64,
    pub resting: bool,
    pub rest_at: u64,
    pub rest: [f32; 3],
}

impl Flight {
    pub fn hidden(&self, now: u64) -> bool {
        now < self.start + self.wait
    }

    pub fn release(&mut self, now: u64) {
        if self.hidden(now) {
            self.wait = if now > self.start { now - self.start } else { 0 };
        }
    }

    pub fn seconds(&self, now: u64) -> f32 {
        if self.hidden(now) || now <= self.start {
            return 0.0;
        }
        let since = now - self.start;
        (if since < 2 * self.wait { 2 * (since - self.wait) } else { since }) as f32 / 1000.0
    }

    pub fn where_at(&self, now: u64) -> [f32; 3] {
        if self.resting {
            return self.rest;
        }
        let t = self.seconds(now);
        [
            self.l.pos[0] + self.l.vel[0] * t,
            self.l.pos[1] + self.l.vel[1] * t,
            self.l.pos[2] + self.l.vel[2] * t + 0.5 * self.l.az * t * t,
        ]
    }

    pub fn velocity(&self, now: u64) -> [f32; 3] {
        let t = if self.resting { 0.0 } else { self.seconds(now) };
        if self.resting {
            [0.0, 0.0, 0.0]
        } else {
            [self.l.vel[0], self.l.vel[1], self.l.vel[2] + self.l.az * t]
        }
    }

    pub fn land(&mut self, now: u64, known: bool, ground: f32) {
        if self.resting || !known {
            return;
        }
        let p = self.where_at(now);
        let v = self.velocity(now);
        if v[2] < 0.0 && p[2] <= ground + K_REST_ABOVE {
            self.resting = true;
            self.rest_at = now;
            self.rest = [p[0], p[1], ground + K_REST_ABOVE];
        }
    }

    pub fn expired(&self, now: u64) -> bool {
        if self.resting {
            now.wrapping_sub(self.rest_at) >= K_REST_MAX_MS
        } else {
            now.wrapping_sub(self.start) >= K_FLY_MAX_MS
        }
    }

    pub fn near_boom(&self, boom: [f32; 3], now: u64) -> bool {
        let p = self.where_at(now);
        let dx = p[0] - boom[0];
        let dy = p[1] - boom[1];
        let dz = p[2] - boom[2];
        dx * dx + dy * dy + dz * dz <= K_BOOM_RADIUS * K_BOOM_RADIUS
    }
}

pub fn facing(v: [f32; 3]) -> (f32, f32) {
    let flat = (v[0] * v[0] + v[1] * v[1]).sqrt();
    let heading = (-v[0]).atan2(v[1]);
    let pitch = v[2].atan2(flat);
    (pitch, heading)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32, eps: f32) -> bool {
        (a - b).abs() <= eps
    }

    #[test]
    fn launch_wire_and_validation() {
        let l = Launch {
            weapon: 0x1234_5678,
            pos: [10.0, -20.0, 5.0],
            vel: [8.0, 2.0, 6.0],
            model: 0x1122_3344_5566_7788,
            az: -9.8,
        };
        let d = encode(&l);
        assert_eq!(d.len(), K_SIZE);
        let r = decode(&d).unwrap();
        assert!(r.weapon == l.weapon && r.model == l.model && near(r.az, -9.8, 0.01) && near(r.vel[2], 6.0, 0.01) && near(r.pos[1], -20.0, 0.01));
        assert!(decode(&d[..K_OLD_SIZE]).is_none());
        let mut bad = l;
        bad.model = 0;
        assert!(decode(&encode(&bad)).is_none());
        let mut bad = l;
        bad.vel[0] = 1000.0;
        assert!(decode(&encode(&bad)).is_none());
        let mut bad = l;
        bad.az = 5.0;
        assert!(decode(&encode(&bad)).is_none());
        let mut bad = l;
        bad.pos[2] = f32::NAN;
        assert!(decode(&encode(&bad)).is_none());
    }

    #[test]
    fn gravity_measure_and_flight() {
        assert!(near(gravity_from(6.0, 4.53, 150), -9.8, 0.05));
        assert_eq!(gravity_from(30.0, 30.0, 150), 0.0);
        assert_eq!(gravity_from(-2.0, 4.0, 150), 0.0);
        assert_eq!(gravity_from(6.0, -20.0, 150), K_GRAVITY_MIN);
        assert_eq!(gravity_from(1.0, 0.0, 0), 0.0);

        let mut m = Measure::default();
        let mut l = Launch::default();
        l.vel[2] = 6.0;
        l.model = 1;
        m.start(&l, 1000);
        assert!(!m.due(1100) && m.due(1150));
        let out = m.finish(true, 4.53, 1150);
        assert!(!m.on && near(out.az, -9.8, 0.05));
        m.start(&l, 2000);
        let out = m.finish(false, 0.0, 2150);
        assert_eq!(out.az, 0.0);

        let mut f = Flight::default();
        f.l.pos[2] = 10.0;
        f.l.vel[0] = 10.0;
        f.l.vel[2] = 5.0;
        f.l.az = -10.0;
        f.start = 1000;
        let p = f.where_at(2000);
        assert!(near(p[0], 10.0, 0.01) && near(p[2], 10.0, 0.01));
        let p = f.where_at(1500);
        assert!(near(p[2], 11.25, 0.01));
        f.land(1500, true, 0.0);
        assert!(!f.resting);
        f.land(3000, true, 0.0);
        assert!(f.resting && near(f.rest[2], K_REST_ABOVE, 0.001) && near(f.rest[0], 20.0, 0.01));
        let p = f.where_at(5000);
        assert!(near(p[0], 20.0, 0.01));
        assert!(!f.expired(3000 + K_REST_MAX_MS - 1) && f.expired(3000 + K_REST_MAX_MS));
        let mut boom = [22.0, 0.0, 0.0];
        assert!(f.near_boom(boom, 5000));
        boom[0] = 40.0;
        assert!(!f.near_boom(boom, 5000));
    }

    #[test]
    fn delayed_release_and_facing() {
        let mut f = Flight::default();
        f.l.vel[1] = 40.0;
        f.start = 0;
        f.land(100, false, 0.0);
        assert!(!f.resting);
        assert!(!f.expired(K_FLY_MAX_MS - 1) && f.expired(K_FLY_MAX_MS));
        let (pitch, heading) = facing([0.0, 40.0, 0.0]);
        assert!(near(pitch, 0.0, 0.01) && near(heading, 0.0, 0.01));
        let (pitch, heading) = facing([-10.0, 0.0, 10.0]);
        assert!(near(heading, 1.5708, 0.01) && near(pitch, 0.7854, 0.01));

        let mut f = Flight::default();
        f.l.vel[0] = 10.0;
        f.start = 1000;
        f.wait = 900;
        let p = f.where_at(1500);
        assert!(f.hidden(1500) && near(p[0], 0.0, 0.01));
        f.release(1600);
        assert!(f.wait == 600 && !f.hidden(1600));
        let p = f.where_at(1600);
        assert!(near(p[0], 0.0, 0.01));
        let p = f.where_at(1900);
        assert!(near(p[0], 6.0, 0.01));
        let p = f.where_at(2200);
        assert!(near(p[0], 12.0, 0.01));
        let p = f.where_at(2500);
        assert!(near(p[0], 15.0, 0.01));
        f.release(3000);
        assert_eq!(f.wait, 600);
        let mut none = Flight::default();
        none.start = 1000;
        assert!(!none.hidden(1000));

        assert!(throw_holds(500, false) && throw_holds(1300, true));
        assert!(!throw_holds(1000, false));
        assert!(!throw_holds(K_THROW_MS, true));
    }
}
