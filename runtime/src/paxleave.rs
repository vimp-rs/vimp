pub const K_AGAIN_MS: u64 = 1500;
pub const K_PULL_GAP_MS: u64 = 250;
pub const K_PUT_OUT_MS: u64 = 4000;
pub const K_GIVE_UP_MS: u64 = 7000;
pub const K_BAIL_SPEED: f32 = 4.0;
pub const K_FLAGS_NORMAL: i32 = 0;
pub const K_FLAGS_BAIL: i32 = 4160;
pub const K_FLAGS_PUT_OUT: i32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Wait,
    Order,
    StopAndOrder,
    Out,
    GiveUp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub act: Act,
    pub flags: i32,
}

impl Default for Step {
    fn default() -> Self {
        Step { act: Act::Wait, flags: K_FLAGS_NORMAL }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Leave {
    pub on: bool,
    pub since: u64,
    pub ordered_at: u64,
    pub orders: i32,
    pub stops: i32,
    pub put_out: bool,
}

impl Leave {
    pub fn begin(&mut self, now: u64) {
        *self = Leave { on: true, since: now, ..Leave::default() };
    }

    pub fn step(&mut self, in_car: bool, pulling: bool, speed: f32, now: u64) -> Step {
        if !self.on {
            return Step::default();
        }
        if !in_car {
            self.on = false;
            return Step { act: Act::Out, flags: 0 };
        }
        let t = now.wrapping_sub(self.since);
        if t >= K_GIVE_UP_MS {
            self.on = false;
            return Step { act: Act::GiveUp, flags: 0 };
        }
        let last = t >= K_PUT_OUT_MS;
        let since_order = now.wrapping_sub(self.ordered_at);
        let due = self.orders == 0
            || since_order >= K_AGAIN_MS
            || (last && !self.put_out)
            || (pulling && since_order >= K_PULL_GAP_MS);
        if !due {
            return Step::default();
        }
        self.orders += 1;
        self.ordered_at = now;
        if pulling {
            self.stops += 1;
        }
        if last {
            self.put_out = true;
        }
        let flags = if last {
            K_FLAGS_PUT_OUT
        } else if speed > K_BAIL_SPEED {
            K_FLAGS_BAIL
        } else {
            K_FLAGS_NORMAL
        };
        Step {
            act: if pulling { Act::StopAndOrder } else { Act::Order },
            flags,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Game {
        takes_ms: u64,
        pull_every_ms: u64,
        speed: f32,
        deaf: bool,
        order_at: u64,
        next_pull: u64,
        ordered: bool,
        pulling: bool,
        in_car: bool,
        plain: i32,
        bail: i32,
        put: i32,
    }

    impl Game {
        fn new() -> Self {
            Game {
                takes_ms: 1000,
                pull_every_ms: 0,
                speed: 0.0,
                deaf: false,
                order_at: 0,
                next_pull: 0,
                ordered: false,
                pulling: false,
                in_car: true,
                plain: 0,
                bail: 0,
                put: 0,
            }
        }

        fn tick(&mut self, now: u64) {
            if self.pull_every_ms != 0 && now >= self.next_pull && self.in_car {
                self.pulling = true;
                self.ordered = false;
                self.next_pull = now + self.pull_every_ms;
            }
            if self.ordered && now.wrapping_sub(self.order_at) >= self.takes_ms {
                self.in_car = false;
            }
        }

        fn order(&mut self, flags: i32, now: u64) {
            if flags == K_FLAGS_PUT_OUT {
                self.put += 1;
                self.in_car = false;
                return;
            }
            if flags == K_FLAGS_BAIL {
                self.bail += 1;
            } else {
                self.plain += 1;
            }
            if self.deaf || self.pulling || (self.speed > K_BAIL_SPEED && flags != K_FLAGS_BAIL) {
                return;
            }
            self.ordered = true;
            self.order_at = now;
        }
    }

    fn run(g: &mut Game, l: &mut Leave) -> u64 {
        let start = 100000u64;
        g.next_pull = start + g.pull_every_ms / 2;
        l.begin(start);
        let mut now = start;
        while now < start + 20000 {
            g.tick(now);
            let s = l.step(g.in_car, g.pulling, g.speed, now);
            match s.act {
                Act::Out => return if now - start != 0 { now - start } else { 1 },
                Act::GiveUp => return 0,
                Act::StopAndOrder => g.pulling = false,
                _ => {}
            }
            if s.act == Act::Order || s.act == Act::StopAndOrder {
                g.order(s.flags, now);
            }
            now += 16;
        }
        0
    }

    #[test]
    fn parked_pulled_moving_and_deaf() {
        let mut g = Game::new();
        let mut l = Leave::default();
        let t = run(&mut g, &mut l);
        assert!((1000..1100).contains(&t) && g.plain == 1 && g.bail == 0 && g.put == 0 && !l.on);

        let mut g = Game::new();
        g.pull_every_ms = 1300;
        let mut l = Leave::default();
        let t = run(&mut g, &mut l);
        assert!(t > 0 && t < 2500 && l.stops >= 1 && g.plain >= 2 && g.put == 0);

        let mut g = Game::new();
        g.pull_every_ms = 32;
        let mut l = Leave::default();
        let t = run(&mut g, &mut l);
        assert!(t >= K_PUT_OUT_MS && t < K_PUT_OUT_MS + 100 && g.put == 1);
        assert!(g.plain <= (K_PUT_OUT_MS / K_PULL_GAP_MS) as i32 + 1);

        let mut g = Game::new();
        g.speed = 20.0;
        g.takes_ms = 400;
        let mut l = Leave::default();
        let t = run(&mut g, &mut l);
        assert!(t >= 400 && t < 500 && g.plain == 0 && g.bail == 1);

        let mut g = Game::new();
        g.deaf = true;
        let mut l = Leave::default();
        let t = run(&mut g, &mut l);
        assert!(t >= K_PUT_OUT_MS && t < K_PUT_OUT_MS + 100 && g.plain == 3 && g.put == 1);
    }

    #[test]
    fn give_up_restart_and_idle() {
        let mut l = Leave::default();
        l.begin(1000);
        let mut a = Act::Wait;
        let mut now = 1000u64;
        while now < 20000 && a != Act::GiveUp {
            a = l.step(true, false, 0.0, now).act;
            now += 16;
        }
        assert!(a == Act::GiveUp && now - 1000 < K_GIVE_UP_MS + 50 && !l.on);
        assert!(l.step(true, false, 0.0, now).act == Act::Wait);
        l.begin(now);
        assert!(l.step(true, false, 0.0, now).act == Act::Order);
        let mut idle = Leave::default();
        assert!(idle.step(true, true, 0.0, 5).act == Act::Wait);
        assert!(idle.step(false, false, 0.0, 5).act == Act::Wait);
    }
}
