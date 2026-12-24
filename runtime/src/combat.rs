use std::collections::VecDeque;

pub const K_SHOT_BLAME_MS: u64 = 1500;
pub const K_SHOT_NEAR_M: f32 = 3.0;
pub const K_SHOT_RANGE_M: f32 = 300.0;
pub const K_RAM_BLAME_MS: u64 = 1000;
pub const K_RAM_RANGE_M: f32 = 6.0;
pub const K_RAM_MIN_SPEED: f32 = 2.0;
pub const K_MELEE_REACH_M: f32 = 2.5;
pub const K_MELEE_BLAME_MS: u64 = 1000;
pub const K_HIT_SUM_MS: u64 = 200;
pub const K_MIN_DROP: i32 = 2;
pub const K_MIRROR_RETRY_MS: u64 = 500;
pub const K_REACT_MIN_DROP: i32 = 5;
pub const K_REACT_GAP_MS: u64 = 1200;
pub const K_REACT_OURS_MS: u64 = 2000;
pub const K_ARMOUR_PARTS: usize = 6;

pub const K_MELEE_WEAPONS: &[u32] = &[
    0,
    0x5595784F,
    0xA2719263,
    0x29E48687,
    0xA856495A,
    0xE9578D10,
    0xD39BACD9,
    0x673FE88A,
    0xDFD9E0BA,
    0x6B992EEE,
    0x1F1A340C,
    0x8D6185FC,
    0x3DEF9F33,
    0x3BB4EDF6,
    0xED6E6008,
    0xE107D85A,
    0x25DCBACC,
    0x44B3E022,
    0xF575FF13,
];

pub fn is_melee(weapon: u32) -> bool {
    K_MELEE_WEAPONS.contains(&weapon)
}

pub fn blow_weapon(in_hand: u64) -> u64 {
    if in_hand != 0 && is_melee(in_hand as u32) {
        in_hand
    } else {
        0xA2719263
    }
}

pub fn dist2(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

pub fn heading_to(from: &[f32; 3], to: &[f32; 3]) -> f32 {
    (-(to[0] - from[0])).atan2(to[1] - from[1])
}

pub fn muzzle(pos: &[f32; 3], to: &[f32; 3], out: &mut [f32; 3]) {
    let from = [pos[0], pos[1], pos[2] + 0.5];
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let k = if len < 0.01 { 0.0 } else { 0.8 / len };
    for i in 0..3 {
        out[i] = from[i] + d[i] * k;
    }
}

pub fn gun_hand(copy: &[f32; 3], at: &[f32; 3], from: &mut [f32; 3], heading: &mut f32) {
    let d = [at[0] - copy[0], at[1] - copy[1]];
    let len = 1e-3f32.max((d[0] * d[0] + d[1] * d[1]).sqrt());
    let fx = d[0] / len;
    let fy = d[1] / len;
    from[0] = copy[0] + fx * 0.5 + fy * 0.2;
    from[1] = copy[1] + fy * 0.5 - fx * 0.2;
    from[2] = copy[2] + 0.45;
    *heading = (-fx).atan2(fy);
    if *heading < 0.0 {
        *heading += 6.2831853;
    }
}

pub fn line_passes(from: &[f32; 3], to: &[f32; 3], at: &[f32; 3], within: f32) -> bool {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if len < 0.01 {
        return false;
    }
    let u = [d[0] / len, d[1] / len, d[2] / len];
    let v = [at[0] - from[0], at[1] - from[1], at[2] - from[2]];
    let t = v[0] * u[0] + v[1] * u[1] + v[2] * u[2];
    if t < -within || t > K_SHOT_RANGE_M {
        return false;
    }
    let p = [v[0] - u[0] * t, v[1] - u[1] * t, v[2] - u[2] * t];
    p[0] * p[0] + p[1] * p[1] + p[2] * p[2] <= within * within
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Me {
    pub ped: bool,
    pub pos: [f32; 3],
    pub weapon: u32,
    pub in_vehicle: bool,
    pub shot: bool,
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub driving: bool,
    pub car_pos: [f32; 3],
    pub car_speed: f32,
    pub melee: bool,
    pub blow: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Shot {
    t: u64,
    from: [f32; 3],
    to: [f32; 3],
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Trail {
    t: u64,
    at: [f32; 3],
}

#[derive(Debug, Clone, Default)]
pub struct Blame {
    pub ped: bool,
    pub in_vehicle: bool,
    pub pos: [f32; 3],
    pub weapon: u32,
    pub melee_at: u64,
    shots: VecDeque<Shot>,
    trail: VecDeque<Trail>,
}

impl Blame {
    pub fn note(&mut self, now: u64, me: &Me) {
        self.ped = me.ped;
        self.in_vehicle = me.in_vehicle;
        self.pos = me.pos;
        self.weapon = me.weapon;
        if me.ped && !me.in_vehicle && (me.blow || (me.melee && is_melee(me.weapon))) {
            self.melee_at = if now != 0 { now } else { 1 };
        }
        if me.shot {
            self.shots.push_back(Shot {
                t: now,
                from: me.from,
                to: me.to,
            });
        }
        while let Some(s) = self.shots.front() {
            if now.wrapping_sub(s.t) > K_SHOT_BLAME_MS {
                self.shots.pop_front();
            } else {
                break;
            }
        }
        if me.driving && me.car_speed >= K_RAM_MIN_SPEED {
            self.trail.push_back(Trail {
                t: now,
                at: me.car_pos,
            });
        }
        while let Some(t) = self.trail.front() {
            if now.wrapping_sub(t.t) > K_RAM_BLAME_MS {
                self.trail.pop_front();
            } else {
                break;
            }
        }
        while self.trail.len() > 256 {
            self.trail.pop_front();
        }
        while self.shots.len() > 256 {
            self.shots.pop_front();
        }
    }

    pub fn shot_lately(&self, now: u64) -> bool {
        match self.shots.back() {
            Some(s) => now.wrapping_sub(s.t) <= K_SHOT_BLAME_MS,
            None => false,
        }
    }

    pub fn last_shot(&self) -> Option<(u64, [f32; 3], [f32; 3])> {
        self.shots.back().map(|s| (s.t, s.from, s.to))
    }

    pub fn shot_at(&self, at: &[f32; 3], now: u64) -> bool {
        self.shots.iter().any(|s| {
            now.wrapping_sub(s.t) <= K_SHOT_BLAME_MS
                && line_passes(&s.from, &s.to, at, K_SHOT_NEAR_M)
        })
    }

    pub fn within_reach(&self, at: &[f32; 3]) -> bool {
        is_melee(self.weapon) && self.in_reach(at)
    }

    pub fn in_reach(&self, at: &[f32; 3]) -> bool {
        self.ped
            && !self.in_vehicle
            && dist2(&self.pos, at) <= K_MELEE_REACH_M * K_MELEE_REACH_M
    }

    pub fn melee_hit(&self, at: &[f32; 3], now: u64) -> bool {
        self.melee_at != 0
            && now >= self.melee_at
            && now - self.melee_at <= K_MELEE_BLAME_MS
            && self.in_reach(at)
    }

    pub fn rammed(&self, at: &[f32; 3], now: u64) -> bool {
        self.trail.iter().any(|t| {
            now.wrapping_sub(t.t) <= K_RAM_BLAME_MS
                && dist2(&t.at, at) <= K_RAM_RANGE_M * K_RAM_RANGE_M
        })
    }
}

pub trait CopyView {
    fn health(&mut self, h: &mut i32) -> bool;
    fn dead(&mut self) -> bool;
    fn damaged_by_me(&mut self) -> bool;
    fn damaged_by_my_car(&mut self) -> bool;
    fn damaged_by_other(&mut self) -> bool;
    fn clear_damage(&mut self);
    fn set_health(&mut self, h: i32);
    fn pos(&mut self, out: &mut [f32; 3]) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    pub report: bool,
    pub mirror: bool,
    pub death: bool,
    pub respawn_ms: u64,
    pub respawn_after_death_ms: u64,
    pub floor: i32,
    pub by_me: i32,
    pub melee_blame: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            report: true,
            mirror: true,
            death: false,
            respawn_ms: 1500,
            respawn_after_death_ms: 400,
            floor: 0,
            by_me: 1,
            melee_blame: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Outcome {
    pub damage: i32,
    pub by_car: bool,
    pub recorded: bool,
    pub melee: bool,
    pub unheld: bool,
    pub killed: bool,
    pub respawn: bool,
    pub under_min: i32,
    pub unconfirmed: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HealthTrack {
    pub have_expected: bool,
    pub expected: i32,
    pub have_applied: bool,
    pub applied: i32,
    pub retry_at: u64,
    pub owed: u32,
    pub owed_by_car: u32,
    pub owed_recorded: bool,
    pub owing: bool,
    pub owed_melee: bool,
    pub owed_since: u64,
    pub dying: bool,
    pub dead_since: u64,
    pub owner_was_dead: bool,
    pub ours_at: u64,
}

impl HealthTrack {
    pub fn update(
        &mut self,
        g: &mut dyn CopyView,
        cfg: &Config,
        me: &Blame,
        owner_health: i32,
        owner_dead: bool,
        now: u64,
    ) -> Outcome {
        let mut out = Outcome::default();
        let mut here = 0i32;
        let mut have_here = g.health(&mut here);
        if have_here && self.have_expected && here < self.expected {
            let by_ped = me.ped && g.damaged_by_me();
            let by_car = me.in_vehicle && g.damaged_by_my_car();
            let mut at = [0f32; 3];
            let have_at = g.pos(&mut at);
            let shot = have_at && me.shot_at(&at, now);
            let close = have_at && me.within_reach(&at);
            let blow = cfg.melee_blame
                && have_at
                && me.melee_hit(&at, now)
                && (by_ped || !g.damaged_by_other());
            let mut weapon = shot || by_ped || close || blow;
            let mut rammed = !weapon && (by_car || (have_at && me.rammed(&at, now)));
            if cfg.by_me > 0 && (weapon || rammed) {
                let sure = by_ped || (cfg.by_me == 1 && (shot || blow));
                let sure_car = !sure && by_car;
                if self.expected - here < K_MIN_DROP {
                    if cfg.report {
                        out.under_min += self.expected - here;
                    }
                    weapon = false;
                    rammed = false;
                } else if !sure && !sure_car {
                    if cfg.report {
                        out.unconfirmed += self.expected - here;
                    }
                    weapon = false;
                    rammed = false;
                } else {
                    weapon = sure;
                    rammed = sure_car;
                }
            }
            if (weapon || rammed) && cfg.report {
                self.ours_at = now;
                let d = self.expected - here;
                let d = if d < 1 { 1u32 } else { d as u32 };
                self.owed += d;
                if rammed {
                    self.owed_by_car += d;
                }
                self.owed_recorded = self.owed_recorded || by_ped || by_car;
                self.owed_melee = self.owed_melee
                    || (weapon
                        && ((blow && (!shot || is_melee(me.weapon)))
                            || (close && !shot)));
                if !self.owing {
                    self.owed_since = now;
                }
                self.owing = true;
            }
            g.clear_damage();
            if !owner_dead && !g.dead() {
                g.set_health(self.expected);
                have_here = g.health(&mut here);
            }
        }
        if self.owing && now.wrapping_sub(self.owed_since) >= K_HIT_SUM_MS {
            out.damage = self.owed.clamp(1, 0xFFFF) as i32;
            out.by_car = self.owed_by_car * 2 > self.owed;
            out.recorded = self.owed_recorded;
            out.melee = self.owed_melee;
            self.owed = 0;
            self.owed_by_car = 0;
            self.owed_recorded = false;
            self.owing = false;
            self.owed_melee = false;
        }
        let want = if cfg.death && cfg.floor > owner_health {
            cfg.floor
        } else {
            owner_health
        };
        if cfg.mirror
            && owner_health > 0
            && !owner_dead
            && have_here
            && here != want
            && (!self.have_applied || self.applied != want || now >= self.retry_at)
            && !g.dead()
        {
            self.have_applied = true;
            self.applied = want;
            self.retry_at = now + K_MIRROR_RETRY_MS;
            g.set_health(want);
            let mut back = 0i32;
            have_here = g.health(&mut back);
            out.unheld = have_here && back != want;
            here = back.min(want);
        }
        self.have_expected = have_here;
        self.expected = here;
        if !cfg.death {
            return out;
        }
        let dead_here = g.dead();
        if owner_dead {
            self.dying = false;
            self.owner_was_dead = true;
            if !dead_here {
                g.set_health(0);
                out.killed = true;
                let mut back = 0i32;
                self.have_expected = g.health(&mut back);
                self.expected = back;
            }
            self.have_applied = false;
        } else if dead_here {
            if !self.dying {
                self.dying = true;
                self.dead_since = now;
            }
            if now.wrapping_sub(self.dead_since)
                >= if self.owner_was_dead {
                    cfg.respawn_after_death_ms
                } else {
                    cfg.respawn_ms
                }
            {
                out.respawn = true;
                *self = HealthTrack::default();
            }
        } else {
            self.dying = false;
            self.owner_was_dead = false;
        }
        out
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HitReact {
    pub last: i32,
    pub at: u64,
}

impl HitReact {
    pub fn update(&mut self, owner_health: i32, owner_dead: bool, ours_at: u64, now: u64) -> i32 {
        let prev = self.last;
        self.last = if owner_health > 0 && !owner_dead {
            owner_health
        } else {
            0
        };
        if prev == 0 || self.last == 0 {
            return 0;
        }
        let drop = prev - self.last;
        if drop < K_REACT_MIN_DROP {
            return 0;
        }
        if ours_at != 0 && now.wrapping_sub(ours_at) < K_REACT_OURS_MS {
            return 0;
        }
        if self.at != 0 && now.wrapping_sub(self.at) < K_REACT_GAP_MS {
            return 0;
        }
        self.at = now;
        drop
    }
}

pub fn absorb(parts: &mut [f32; K_ARMOUR_PARTS], dmg: i32) -> i32 {
    const ORDER: [usize; K_ARMOUR_PARTS] = [1, 0, 2, 3, 4, 5];
    let mut left = dmg.max(0) as f32;
    for i in ORDER {
        if left <= 0.0 {
            break;
        }
        if !(parts[i] > 0.0) {
            continue;
        }
        let take = parts[i].min(left);
        parts[i] -= take;
        left -= take;
    }
    (left - 0.001).ceil() as i32
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HurtCheck {
    pub waiting: bool,
    pub before: i32,
    pub amount: i32,
    pub at: u64,
}

impl HurtCheck {
    pub const K_WAIT_MS: u64 = 300;

    pub fn given(&mut self, health: i32, dmg: i32, now: u64) {
        if !self.waiting {
            self.before = health;
            self.amount = 0;
            self.at = now;
        }
        self.waiting = true;
        self.amount += dmg;
    }

    pub fn due(&mut self, health: i32, dead: bool, now: u64) -> i32 {
        if !self.waiting || now.wrapping_sub(self.at) < Self::K_WAIT_MS {
            return -1;
        }
        self.waiting = false;
        if dead {
            return -1;
        }
        let want = (self.before - self.amount).max(0);
        if health > self.before - (self.amount + 1) / 2 {
            want
        } else {
            -1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const K_PISTOL: u32 = 0x1B06D571;
    const K_UNARMED: u32 = 0x5595784F;

    #[derive(Default)]
    struct Stub {
        hp: i32,
        by_me: bool,
        by_car: bool,
        by_other: bool,
        refuse_set: bool,
        at: [f32; 3],
        sets: i32,
    }

    impl Stub {
        fn new(hp: i32, x: f32) -> Self {
            Stub {
                hp,
                at: [x, 0.0, 0.0],
                ..Default::default()
            }
        }
        fn hurt(&mut self, d: i32, me: bool, car: bool) {
            self.hp -= d;
            self.by_me = self.by_me || me;
            self.by_car = self.by_car || car;
        }
        fn hurt_plain(&mut self, d: i32) {
            self.hurt(d, false, false);
        }
    }

    impl CopyView for Stub {
        fn health(&mut self, h: &mut i32) -> bool {
            *h = self.hp;
            true
        }
        fn dead(&mut self) -> bool {
            self.hp <= 0
        }
        fn damaged_by_me(&mut self) -> bool {
            self.by_me
        }
        fn damaged_by_my_car(&mut self) -> bool {
            self.by_car
        }
        fn damaged_by_other(&mut self) -> bool {
            self.by_other
        }
        fn clear_damage(&mut self) {
            self.by_me = false;
            self.by_car = false;
            self.by_other = false;
        }
        fn set_health(&mut self, h: i32) {
            if self.refuse_set {
                return;
            }
            self.hp = h;
            self.sets += 1;
        }
        fn pos(&mut self, out: &mut [f32; 3]) -> bool {
            *out = self.at;
            true
        }
    }

    fn me(weapon: u32, x: f32) -> Me {
        Me {
            ped: true,
            pos: [x, 0.0, 0.0],
            weapon,
            ..Default::default()
        }
    }

    fn shot_at(x: f32, y: f32, z: f32) -> Me {
        let mut m = me(K_PISTOL, 0.0);
        m.shot = true;
        let to = [x, y, z];
        muzzle(&m.pos, &to, &mut m.from);
        m.to = to;
        m
    }

    #[test]
    fn geometry_and_melee_weapons() {
        let o = [0f32, 0.0, 0.0];
        let north = [0f32, 10.0, 0.0];
        let west = [-10f32, 0.0, 0.0];
        assert!(heading_to(&o, &north).abs() < 1e-6);
        assert!((heading_to(&o, &west) - 1.5707963).abs() < 1e-5);
        let to = [0f32, 10.0, 0.5];
        let mut m = [0f32; 3];
        muzzle(&o, &to, &mut m);
        assert!((m[1] - 0.8).abs() < 1e-5 && (m[2] - 0.5).abs() < 1e-5);
        let a = [0f32, 0.0, 0.0];
        let b = [10f32, 0.0, 0.0];
        let ahead = [25f32, 2.0, 0.0];
        let behind = [-5f32, 0.0, 0.0];
        assert!(line_passes(&a, &b, &ahead, K_SHOT_NEAR_M));
        assert!(!line_passes(&a, &b, &behind, K_SHOT_NEAR_M));
        assert!(is_melee(0) && is_melee(K_UNARMED) && !is_melee(K_PISTOL));
        let copy = [0f32, 0.0, 1.0];
        let at1 = [0f32, 20.0, 1.0];
        let mut hand = [0f32; 3];
        let mut h = -1f32;
        gun_hand(&copy, &at1, &mut hand, &mut h);
        assert!(
            (hand[0] - 0.2).abs() < 1e-5
                && (hand[1] - 0.5).abs() < 1e-5
                && (hand[2] - 1.45).abs() < 1e-5
                && h.abs() < 1e-5
        );
        let east = [20f32, 0.0, 1.0];
        gun_hand(&copy, &east, &mut hand, &mut h);
        assert!(
            (h - 4.712389).abs() < 1e-4
                && (hand[0] - 0.5).abs() < 1e-5
                && (hand[1] + 0.2).abs() < 1e-5
        );
    }

    #[test]
    fn reported_followed_floor_and_deaths() {
        let mut g = Stub::new(200, 5.0);
        let mut b = Blame::default();
        b.note(0, &me(K_PISTOL, 0.0));
        let cfg = Config::default();
        let mut t = HealthTrack::default();
        assert_eq!(t.update(&mut g, &cfg, &b, 200, false, 0).damage, 0);
        g.hurt(40, true, false);
        assert_eq!(t.update(&mut g, &cfg, &b, 200, false, 10).damage, 0);
        assert_eq!(g.hp, 200);
        g.hurt(15, true, false);
        t.update(&mut g, &cfg, &b, 200, false, 100);
        let o = t.update(&mut g, &cfg, &b, 200, false, 10 + K_HIT_SUM_MS);
        assert!(o.damage == 55 && !o.by_car && o.recorded);
        g.hurt_plain(10);
        t.update(&mut g, &cfg, &b, 200, false, 400);
        assert_eq!(t.update(&mut g, &cfg, &b, 200, false, 400 + K_HIT_SUM_MS).damage, 0);
        assert_eq!(g.hp, 200);
        t.update(&mut g, &cfg, &b, 160, false, 1000);
        assert_eq!(g.hp, 160);
        let mut off = Config::default();
        off.report = false;
        g.hurt(5, true, false);
        t.update(&mut g, &off, &b, 160, false, 1100);
        assert_eq!(t.update(&mut g, &off, &b, 160, false, 1100 + K_HIT_SUM_MS).damage, 0);

        let mut b = Blame::default();
        b.ped = true;
        let mut cfg = Config::default();
        cfg.death = true;
        cfg.floor = 100;
        let mut g = Stub::new(200, 5.0);
        let mut t = HealthTrack::default();
        t.update(&mut g, &cfg, &b, 24, false, 0);
        assert_eq!(g.hp, 100);
        g.hurt(10, true, false);
        t.update(&mut g, &cfg, &b, 24, false, 100);
        assert!(!g.dead() && g.hp == 100);
        let o = t.update(&mut g, &cfg, &b, 24, false, 100 + K_HIT_SUM_MS);
        assert_eq!(o.damage, 10);
        t.update(&mut g, &cfg, &b, 120, false, 2000);
        assert_eq!(g.hp, 120);
        assert!(t.update(&mut g, &cfg, &b, 0, true, 3000).killed && g.hp <= 0);
        let mut h = Stub::new(200, 5.0);
        let mut th = HealthTrack::default();
        let mut off = cfg;
        off.floor = 0;
        th.update(&mut h, &off, &b, 24, false, 0);
        assert_eq!(h.hp, 24);
        let mut k = Stub::new(200, 5.0);
        let mut tk = HealthTrack::default();
        let mut no_death = cfg;
        no_death.death = false;
        tk.update(&mut k, &no_death, &b, 24, false, 0);
        assert_eq!(k.hp, 24);

        let mut g = Stub::new(200, 5.0);
        let b = Blame::default();
        let mut cfg = Config::default();
        cfg.death = true;
        let mut t = HealthTrack::default();
        t.update(&mut g, &cfg, &b, 200, false, 0);
        let o = t.update(&mut g, &cfg, &b, 0, true, 100);
        assert!(o.killed && g.hp <= 0);
        assert!(
            !t.update(&mut g, &cfg, &b, 0, true, 5000).respawn
                && !t.update(&mut g, &cfg, &b, 0, true, 5000).killed
        );
        assert!(!t.update(&mut g, &cfg, &b, 200, false, 6000).respawn);
        assert!(!t.update(&mut g, &cfg, &b, 200, false, 6000 + cfg.respawn_after_death_ms - 1).respawn);
        assert!(t.update(&mut g, &cfg, &b, 200, false, 6000 + cfg.respawn_after_death_ms).respawn);
        assert!(cfg.respawn_after_death_ms < cfg.respawn_ms);

        let mut h = Stub::new(200, 5.0);
        let mut th = HealthTrack::default();
        th.update(&mut h, &cfg, &b, 200, false, 0);
        h.hurt_plain(500);
        th.update(&mut h, &cfg, &b, 200, false, 100);
        assert!(h.hp <= 0);
        assert!(th.update(&mut h, &cfg, &b, 200, false, 100 + cfg.respawn_ms).respawn);

        let mut k = Stub::new(200, 5.0);
        k.refuse_set = true;
        let mut tk = HealthTrack::default();
        let mut tries = 0;
        let mut remade = false;
        let mut ms = 0;
        while ms < 3000 {
            let ok = tk.update(&mut k, &cfg, &b, 0, true, ms);
            tries += ok.killed as i32;
            remade = remade || ok.respawn;
            ms += 100;
        }
        assert!(tries == 30 && k.hp == 200 && !remade);
        let off = Config::default();
        let mut to = HealthTrack::default();
        let mut d = Stub::new(200, 5.0);
        to.update(&mut d, &off, &b, 0, true, 0);
        assert_eq!(d.hp, 200);
    }

    #[test]
    fn shots_rams_punches_and_filters() {
        let mut g = Stub::new(200, 5.0);
        let mut b = Blame::default();
        b.note(0, &me(K_PISTOL, 0.0));
        let cfg = Config::default();
        let mut t = HealthTrack::default();
        t.update(&mut g, &cfg, &b, 200, false, 0);
        b.note(100, &shot_at(5.0, 0.0, 0.5));
        g.hurt_plain(30);
        t.update(&mut g, &cfg, &b, 200, false, 100 + K_SHOT_BLAME_MS);
        assert_eq!(t.update(&mut g, &cfg, &b, 200, false, 100 + K_SHOT_BLAME_MS + K_HIT_SUM_MS).damage, 30);
        g.hurt_plain(30);
        let late = 200 + K_SHOT_BLAME_MS + K_HIT_SUM_MS;
        t.update(&mut g, &cfg, &b, 200, false, late);
        assert_eq!(t.update(&mut g, &cfg, &b, 200, false, late + K_HIT_SUM_MS).damage, 0);

        let mut g2 = Stub::new(200, 20.0);
        g2.at[1] = 8.0;
        let mut t2 = HealthTrack::default();
        let mut b2 = Blame::default();
        t2.update(&mut g2, &cfg, &b2, 200, false, 0);
        for ms in [100u64, 150, 200] {
            b2.note(ms, &shot_at(20.0, 0.0, 0.0));
        }
        g2.hurt_plain(150);
        t2.update(&mut g2, &cfg, &b2, 200, false, 250);
        assert_eq!(t2.update(&mut g2, &cfg, &b2, 200, false, 250 + K_HIT_SUM_MS).damage, 0);

        let mut g = Stub::new(200, 3.0);
        let mut b = Blame::default();
        b.note(0, &me(K_PISTOL, 0.0));
        let mut cfg = Config::default();
        cfg.by_me = 0;
        let mut t = HealthTrack::default();
        t.update(&mut g, &cfg, &b, 200, false, 0);
        g.refuse_set = true;
        g.hurt_plain(70);
        let mut sent = 0;
        let mut ms = 100u64;
        while ms < 2000 {
            let mut m = me(K_PISTOL, 0.0);
            m.in_vehicle = true;
            m.driving = true;
            m.car_pos[0] = 2.0;
            m.car_speed = 8.0;
            b.note(ms, &m);
            sent += t.update(&mut g, &cfg, &b, 200, false, ms).damage;
            ms += 50;
        }
        assert_eq!(sent, 70);
        let mut changes = 0;
        let mut ms = 2000u64;
        while ms < 4000 {
            if ms == 3000 {
                g.refuse_set = false;
            }
            let before = g.hp;
            t.update(&mut g, &cfg, &b, 160, false, ms);
            changes += (before != g.hp) as i32;
            ms += 50;
        }
        assert!(g.hp == 160 && changes == 1);

        let mut g = Stub::new(200, 20.0);
        let mut b = Blame::default();
        let mut cfg = Config::default();
        cfg.by_me = 0;
        let mut t = HealthTrack::default();
        t.update(&mut g, &cfg, &b, 200, false, 0);
        for a in [(0u64, 5.0f32), (500, 12.0), (1000, 16.0)] {
            let mut m = me(K_PISTOL, a.1);
            m.in_vehicle = true;
            m.driving = true;
            m.car_pos[0] = a.1;
            m.car_speed = 15.0;
            b.note(a.0, &m);
        }
        g.hurt_plain(120);
        t.update(&mut g, &cfg, &b, 200, false, 1300);
        let o = t.update(&mut g, &cfg, &b, 200, false, 1300 + K_HIT_SUM_MS);
        assert!(o.damage == 120 && o.by_car && !o.recorded);
        let mut parked = Blame::default();
        let mut p = me(K_PISTOL, 0.0);
        p.in_vehicle = true;
        p.driving = true;
        p.car_pos[0] = 19.0;
        p.car_speed = 0.5;
        parked.note(5000, &p);
        let at = [20f32, 0.0, 0.0];
        let far = [40f32, 0.0, 0.0];
        assert!(!parked.rammed(&at, 5000));
        assert!(!b.rammed(&at, 1000 + K_RAM_BLAME_MS + 1) && !b.rammed(&far, 1000));

        let mut h = Stub::new(200, 1.5);
        let mut fist = Blame::default();
        fist.note(0, &me(0, 0.0));
        let mut th = HealthTrack::default();
        th.update(&mut h, &cfg, &fist, 200, false, 0);
        h.hurt_plain(25);
        th.update(&mut h, &cfg, &fist, 200, false, 50);
        assert_eq!(th.update(&mut h, &cfg, &fist, 200, false, 50 + K_HIT_SUM_MS).damage, 25);
        let near = [1.5f32, 0.0, 0.0];
        let mut gun = Blame::default();
        gun.note(10, &me(K_PISTOL, 0.0));
        let mut away = Blame::default();
        away.note(10, &me(K_UNARMED, -5.0));
        assert!(!gun.within_reach(&near) && !away.within_reach(&near) && !Blame::default().within_reach(&near));

        let one = Config::default();
        assert_eq!(one.by_me, 1);
        let mut g = Stub::new(200, 1.5);
        let mut b = Blame::default();
        b.note(0, &me(0, 0.0));
        let mut t = HealthTrack::default();
        t.update(&mut g, &one, &b, 200, false, 0);
        g.hurt_plain(25);
        let mut o = t.update(&mut g, &one, &b, 200, false, 50);
        o.damage += t.update(&mut g, &one, &b, 200, false, 50 + K_HIT_SUM_MS).damage;
        assert!(o.damage == 0 && o.unconfirmed == 25);
        assert_eq!(g.hp, 200);
        g.hurt(25, true, false);
        t.update(&mut g, &one, &b, 200, false, 500);
        assert_eq!(t.update(&mut g, &one, &b, 200, false, 500 + K_HIT_SUM_MS).damage, 25);
        g.hurt(1, true, false);
        let mut s = t.update(&mut g, &one, &b, 200, false, 1000);
        s.damage += t.update(&mut g, &one, &b, 200, false, 1000 + K_HIT_SUM_MS).damage;
        assert!(s.damage == 0 && s.under_min == 1 && g.hp == 200);
        let mut sent = 0;
        let mut ms = 2000u64;
        while ms < 4000 {
            g.hurt(1, true, false);
            sent += t.update(&mut g, &one, &b, 200, false, ms).damage;
            ms += 100;
        }
        assert_eq!(sent, 0);

        let mut two = Config::default();
        two.by_me = 2;
        for mode in [1, 2] {
            let cfg = if mode == 1 { one } else { two };
            let mut g = Stub::new(200, 5.0);
            let mut b = Blame::default();
            b.note(0, &me(K_PISTOL, 0.0));
            let mut t = HealthTrack::default();
            t.update(&mut g, &cfg, &b, 200, false, 0);
            b.note(100, &shot_at(5.0, 0.0, 0.5));
            g.hurt_plain(30);
            t.update(&mut g, &cfg, &b, 200, false, 150);
            let d = t.update(&mut g, &cfg, &b, 200, false, 150 + K_HIT_SUM_MS).damage;
            assert_eq!(d, if mode == 1 { 30 } else { 0 });
        }
        let mut g = Stub::new(200, 20.0);
        let mut b = Blame::default();
        let mut m = me(K_PISTOL, 18.0);
        m.in_vehicle = true;
        m.driving = true;
        m.car_pos[0] = 18.0;
        m.car_speed = 12.0;
        b.note(0, &m);
        let mut t = HealthTrack::default();
        t.update(&mut g, &two, &b, 200, false, 0);
        g.hurt(60, false, true);
        t.update(&mut g, &two, &b, 200, false, 100);
        let o = t.update(&mut g, &two, &b, 200, false, 100 + K_HIT_SUM_MS);
        assert!(o.damage == 60 && o.by_car && o.recorded);
        g.hurt_plain(60);
        t.update(&mut g, &two, &b, 200, false, 400);
        assert_eq!(t.update(&mut g, &two, &b, 200, false, 400 + K_HIT_SUM_MS).damage, 0);
    }

    #[test]
    fn melee_fights_hurts_armour_and_reactions() {
        let fighting = |weapon: u32, x: f32| {
            let mut m = me(weapon, x);
            m.melee = true;
            m
        };
        let cfg = Config::default();
        let mut g = Stub::new(200, 1.5);
        let mut b = Blame::default();
        b.note(0, &fighting(0, 0.0));
        let mut t = HealthTrack::default();
        t.update(&mut g, &cfg, &b, 200, false, 0);
        g.hurt_plain(25);
        t.update(&mut g, &cfg, &b, 200, false, 50);
        let o = t.update(&mut g, &cfg, &b, 200, false, 50 + K_HIT_SUM_MS);
        assert!(o.damage == 25 && o.melee && !o.recorded);
        assert_eq!(g.hp, 200);
        g.hurt_plain(1);
        let mut s = t.update(&mut g, &cfg, &b, 200, false, 600);
        s.damage += t.update(&mut g, &cfg, &b, 200, false, 600 + K_HIT_SUM_MS).damage;
        assert!(s.damage == 0 && s.under_min == 1);
        g.hurt_plain(25);
        let late = K_MELEE_BLAME_MS + 500;
        let mut l = t.update(&mut g, &cfg, &b, 200, false, late);
        l.damage += t.update(&mut g, &cfg, &b, 200, false, late + K_HIT_SUM_MS).damage;
        assert!(l.damage == 0 && l.unconfirmed == 25);

        let mut g = Stub::new(200, 1.5);
        let mut b = Blame::default();
        b.note(0, &fighting(0, 0.0));
        let mut t = HealthTrack::default();
        t.update(&mut g, &cfg, &b, 200, false, 0);
        g.hurt_plain(25);
        g.by_other = true;
        let mut o = t.update(&mut g, &cfg, &b, 200, false, 50);
        o.damage += t.update(&mut g, &cfg, &b, 200, false, 50 + K_HIT_SUM_MS).damage;
        assert!(o.damage == 0 && o.unconfirmed == 25);
        assert_eq!(g.hp, 200);
        g.hurt(25, true, false);
        g.by_other = true;
        t.update(&mut g, &cfg, &b, 200, false, 400);
        o = t.update(&mut g, &cfg, &b, 200, false, 400 + K_HIT_SUM_MS);
        assert!(o.damage == 25 && o.recorded);

        let mut off = cfg;
        off.melee_blame = false;
        let mut g = Stub::new(200, 1.5);
        let mut b = Blame::default();
        b.note(0, &fighting(0, 0.0));
        let mut t = HealthTrack::default();
        t.update(&mut g, &off, &b, 200, false, 0);
        g.hurt_plain(25);
        let mut o = t.update(&mut g, &off, &b, 200, false, 50);
        o.damage += t.update(&mut g, &off, &b, 200, false, 50 + K_HIT_SUM_MS).damage;
        assert!(o.damage == 0 && o.unconfirmed == 25);

        let mut g = Stub::new(200, 4.0);
        let mut b = Blame::default();
        b.note(0, &fighting(0, 0.0));
        let mut t = HealthTrack::default();
        t.update(&mut g, &cfg, &b, 200, false, 0);
        g.hurt_plain(25);
        let mut o = t.update(&mut g, &cfg, &b, 200, false, 50);
        o.damage += t.update(&mut g, &cfg, &b, 200, false, 50 + K_HIT_SUM_MS).damage;
        assert_eq!(o.damage, 0);
        let mut gun = Blame::default();
        gun.note(0, &fighting(K_PISTOL, 0.0));
        let near = [1.5f32, 0.0, 0.0];
        assert!(!gun.melee_hit(&near, 10));
        let mut butt = fighting(K_PISTOL, 0.0);
        butt.blow = true;
        gun.note(20, &butt);
        assert!(gun.melee_hit(&near, 30) && !gun.melee_hit(&near, 21 + K_MELEE_BLAME_MS));
        let mut hit = Stub::new(200, 1.5);
        let mut h = HealthTrack::default();
        h.update(&mut hit, &cfg, &gun, 200, false, 30);
        hit.hurt_plain(70);
        h.update(&mut hit, &cfg, &gun, 200, false, 40);
        o = h.update(&mut hit, &cfg, &gun, 200, false, 40 + K_HIT_SUM_MS);
        assert!(o.damage == 70 && o.melee);
        assert!(
            blow_weapon(0) == 0xA2719263
                && blow_weapon(K_PISTOL as u64) == 0xA2719263
                && blow_weapon(0x6B992EEE) == 0x6B992EEE
        );
        butt.shot = true;
        butt.to[0] = 5.0;
        gun.note(400, &butt);
        hit.hurt_plain(30);
        h.update(&mut hit, &cfg, &gun, 200, false, 410);
        o = h.update(&mut hit, &cfg, &gun, 200, false, 410 + K_HIT_SUM_MS);
        assert!(o.damage == 30 && !o.melee);
        let mut car = Blame::default();
        let mut m = fighting(0, 0.0);
        m.in_vehicle = true;
        car.note(0, &m);
        assert!(!car.melee_hit(&near, 10));

        let mut two = cfg;
        two.by_me = 2;
        let mut g = Stub::new(200, 1.5);
        let mut b = Blame::default();
        b.note(0, &fighting(0, 0.0));
        let mut t = HealthTrack::default();
        t.update(&mut g, &two, &b, 200, false, 0);
        g.hurt_plain(25);
        let mut o = t.update(&mut g, &two, &b, 200, false, 50);
        o.damage += t.update(&mut g, &two, &b, 200, false, 50 + K_HIT_SUM_MS).damage;
        assert_eq!(o.damage, 0);

        let mut h = HurtCheck::default();
        h.given(180, 40, 1000);
        assert_eq!(h.due(180, false, 1100), -1);
        assert_eq!(h.due(140, false, 1300), -1);
        h.given(180, 40, 2000);
        h.given(180, 30, 2100);
        assert_eq!(h.due(180, false, 2400), 110);
        assert_eq!(h.due(180, false, 3000), -1);
        h.given(20, 50, 4000);
        assert_eq!(h.due(20, false, 4400), 0);
        h.given(100, 30, 5000);
        assert_eq!(h.due(100, true, 5400), -1);

        let mut none = [-1f32; K_ARMOUR_PARTS];
        assert_eq!(absorb(&mut none, 40), 40);
        let mut vest = [-1f32, 150.0, -1.0, -1.0, -1.0, -1.0];
        assert!(absorb(&mut vest, 40) == 0 && vest[1] == 110.0);
        assert!(absorb(&mut vest, 130) == 20 && vest[1] == 0.0);
        assert_eq!(absorb(&mut vest, 30), 30);
        let mut two_arm = [10f32, 20.0, -1.0, -1.0, -1.0, -1.0];
        assert!(absorb(&mut two_arm, 25) == 0 && two_arm[1] == 0.0 && two_arm[0] == 5.0);
        assert!(absorb(&mut two_arm, -5) == 0 && two_arm[0] == 5.0);

        let mut r = HitReact::default();
        assert_eq!(r.update(200, false, 0, 1000), 0);
        assert_eq!(r.update(180, false, 0, 1100), 20);
        assert_eq!(r.update(178, false, 0, 3000), 0);
        assert_eq!(r.update(150, false, 0, 3500), 28);
        assert_eq!(r.update(130, false, 0, 4000), 0);
        assert_eq!(r.update(100, false, 4500, 5000), 0);
        assert_eq!(r.update(70, false, 4500, 6600), 30);
        assert_eq!(r.update(0, true, 0, 9000), 0);
        assert_eq!(r.update(200, false, 0, 12000), 0);
        assert_eq!(r.update(260, false, 0, 13000), 0);
        assert_eq!(r.update(0, false, 0, 14000), 0);
        assert_eq!(r.update(200, false, 0, 15000), 0);
    }
}
