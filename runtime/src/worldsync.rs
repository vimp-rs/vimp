pub const KIND_HELLO_WORLD: u8 = 39;
pub const KIND_WORLD: u8 = 40;
pub const K_YIELD_MS: u64 = 10000;
pub const K_SET_CURR_WEATHER_STATE: u64 = 0x5E2192A205C1C357;
pub const K_SET_MS_PER_MINUTE: u64 = 0xB7253097FB1124C7;

#[derive(Debug, Clone, PartialEq)]
pub struct World {
    pub have: bool,
    pub at: u64,
    pub minute: f64,
    pub ms_per_minute: u16,
    pub no_clock: bool,
    pub weather: u32,
    pub blend_s: u16,
}

impl Default for World {
    fn default() -> Self {
        World {
            have: false,
            at: 0,
            minute: 0.0,
            ms_per_minute: 2000,
            no_clock: false,
            weather: 0,
            blend_s: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Blend {
    pub from: u32,
    pub to: u32,
    pub since: u64,
    pub ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub world: World,
    pub applied_at: u64,
    pub yielded: bool,
    pub broken: bool,
    pub paused: bool,
    pub force: bool,
    pub scale_set: u16,
    pub shown: u32,
    pub blend: Blend,
    pub sum_at: u64,
    pub clock_sets: u32,
    pub weather_changes: u32,
    pub yields: u32,
    pub ready_since: u64,
}

impl Default for State {
    fn default() -> Self {
        State {
            world: World::default(),
            applied_at: 0,
            yielded: false,
            broken: false,
            paused: false,
            force: true,
            scale_set: 0,
            shown: 0,
            blend: Blend::default(),
            sum_at: 0,
            clock_sets: 0,
            weather_changes: 0,
            yields: 0,
            ready_since: 0,
        }
    }
}

pub trait Host {
    fn world_sync(&mut self) -> bool;
    fn my_id(&mut self) -> i32;
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn log(&mut self, line: &str);
    fn player_ped_valid(&mut self) -> bool;
    fn loading_screen_active(&mut self) -> bool;
    fn screen_faded_in(&mut self) -> bool;
    fn world_touched_ago_ms(&mut self) -> u64;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn set_ms_per_minute(&mut self, scale: u16) -> bool;
    fn set_clock_time(&mut self, h: i32, m: i32, s: i32) -> bool;
    fn pause_clock(&mut self, frozen: bool) -> bool;
    fn clock_now(&mut self) -> Option<(i32, i32)>;
    fn say_weather(&mut self, weather: u32) -> bool;
    fn blend_weather(&mut self, from: u32, to: u32, share: f32) -> bool;
}

impl State {
    pub fn hello<H: Host>(&mut self, host: &mut H) {
        if host.world_sync() {
            host.send_blob(KIND_HELLO_WORLD, &[]);
        }
    }

    pub fn unpause<H: Host>(&mut self, host: &mut H) {
        if !self.paused {
            return;
        }
        host.pause_clock(false);
        self.paused = false;
    }

    pub fn reset<H: Host>(&mut self, host: &mut H) {
        self.unpause(host);
        self.world = World::default();
        self.blend = Blend::default();
        self.force = true;
    }

    pub fn on_blob<H: Host>(&mut self, kind: u8, b: &[u8], now: u64, host: &mut H) -> bool {
        if kind != KIND_WORLD {
            return false;
        }
        if b.len() < 10 || b[0] > 23 || b[1] > 59 || b[2] > 59 {
            return true;
        }
        let mut w = World::default();
        w.have = true;
        w.at = now;
        w.minute = b[0] as f64 * 60.0 + b[1] as f64 + b[2] as f64 / 60.0;
        w.no_clock = (b[3] & 2) != 0;
        w.ms_per_minute = if (b[3] & 1) != 0 {
            0
        } else {
            u16::from_le_bytes([b[4], b[5]])
        };
        w.weather = u32::from_le_bytes([b[6], b[7], b[8], b[9]]);
        w.blend_s = if b.len() >= 12 {
            u16::from_le_bytes([b[10], b[11]])
        } else {
            0
        };
        if !self.world.have
            || w.weather != self.world.weather
            || w.ms_per_minute != self.world.ms_per_minute
            || w.no_clock != self.world.no_clock
        {
            let clock = if w.no_clock {
                "none (each game keeps its own)".to_string()
            } else {
                let mut text = format!("{}:", b[0]);
                if b[1] < 10 {
                    text.push('0');
                }
                text.push_str(&b[1].to_string());
                if w.ms_per_minute != 0 {
                    text.push_str(&format!(", {} ms a game minute", w.ms_per_minute));
                } else {
                    text.push_str(", stands still");
                }
                text
            };
            let suffix = if host.world_sync() {
                ""
            } else {
                " (world_sync=0: not applied)"
            };
            host.log(&format!(
                "world: the server's clock {}, weather 0x{:08X} (a change takes {} s){}",
                clock, w.weather, w.blend_s, suffix
            ));
        }
        self.world = w;
        self.applied_at = 0;
        true
    }

    pub fn minute_now(&self, now: u64) -> f64 {
        let mut m = self.world.minute;
        if self.world.ms_per_minute != 0 {
            m += now.wrapping_sub(self.world.at) as f64 / self.world.ms_per_minute as f64;
        }
        m % 1440.0
    }

    fn off<H: Host>(&mut self, what: &str, host: &mut H) {
        self.broken = true;
        host.log(&format!("world: off: {} failed (guarded)", what));
    }

    fn summary<H: Host>(&mut self, now: u64, host: &mut H) {
        if now.wrapping_sub(self.sum_at) < 60000 {
            return;
        }
        if self.sum_at != 0 && (self.clock_sets != 0 || self.weather_changes != 0 || self.yields != 0) {
            let who = if self.yielded {
                "a resource owns the world now"
            } else if self.yields != 0 {
                "a resource took it and gave it back"
            } else {
                "the server's"
            };
            host.log(&format!(
                "world: last minute: clock set {} times, weather changed {} times, {}",
                self.clock_sets, self.weather_changes, who
            ));
        }
        self.sum_at = now;
        self.clock_sets = 0;
        self.weather_changes = 0;
        self.yields = 0;
    }

    fn apply_clock<H: Host>(
        &mut self,
        host: &mut H,
        h: i32,
        m: i32,
        s: i32,
        set_clock: bool,
        frozen: bool,
        scale: u16,
    ) -> bool {
        if scale != 0 && scale != self.scale_set && host.native_exists(K_SET_MS_PER_MINUTE) {
            if !host.set_ms_per_minute(scale) {
                return false;
            }
            self.scale_set = scale;
        }
        if set_clock && !host.set_clock_time(h, m, s) {
            return false;
        }
        if (frozen || self.paused) && !host.pause_clock(frozen) {
            return false;
        }
        true
    }

    pub fn step<H: Host>(&mut self, now: u64, host: &mut H) {
        if !host.world_sync() || !self.world.have || self.broken || host.my_id() < 0 {
            return;
        }
        if !host.player_ped_valid() || host.loading_screen_active() || !host.screen_faded_in() {
            self.ready_since = 0;
            return;
        }
        if self.ready_since == 0 {
            self.ready_since = now;
        }
        if now.wrapping_sub(self.ready_since) < 3000 {
            return;
        }
        self.summary(now, host);
        if self.blend.to != 0 {
            let share = if self.blend.ms != 0 {
                now.wrapping_sub(self.blend.since) as f32 / self.blend.ms as f32
            } else {
                1.0
            };
            if share >= 1.0 {
                if !host.say_weather(self.blend.to) {
                    self.off("SET_WEATHER_TYPE", host);
                    return;
                }
                self.blend = Blend::default();
            } else if !host.blend_weather(self.blend.from, self.blend.to, share) {
                host.log("world: SET_CURR_WEATHER_STATE failed (guarded): weather changes at once from now on");
                self.world.blend_s = 0;
                self.blend.ms = 0;
            }
        }
        if self.applied_at != 0 && now.wrapping_sub(self.applied_at) < 1000 {
            return;
        }
        self.applied_at = now;
        if host.world_touched_ago_ms() < K_YIELD_MS {
            if !self.yielded {
                self.yielded = true;
                self.yields = self.yields.wrapping_add(1);
                self.blend = Blend::default();
                host.log("world: a resource sets the time or weather: it wins here (the server's clock waits)");
            }
            return;
        }
        if self.yielded {
            self.yielded = false;
            self.force = true;
            self.shown = 0;
            self.paused = true;
            host.log(&format!(
                "world: no resource set the time or weather for {} s: the server's clock again",
                K_YIELD_MS / 1000
            ));
        }
        if self.world.no_clock {
            self.unpause(host);
        } else {
            let want = self.minute_now(now);
            let h = ((want / 60.0) as i32) % 24;
            let m = (want as i32) % 60;
            let s = (((want - want.floor()) * 60.0) as i32) % 60;
            let Some((gh, gm)) = host.clock_now() else {
                self.off("GET_CLOCK_HOURS", host);
                return;
            };
            let mut diff = ((gh * 60 + gm) - (h * 60 + m)).abs();
            if diff > 720 {
                diff = 1440 - diff;
            }
            let frozen = self.world.ms_per_minute == 0;
            let set_clock = self.force || frozen || diff >= 2;
            let scale = self.world.ms_per_minute;
            if !self.apply_clock(host, h, m, s, set_clock, frozen, scale) {
                self.off("a clock native", host);
                return;
            }
            if set_clock && !frozen {
                self.clock_sets = self.clock_sets.wrapping_add(1);
            }
            if set_clock && !frozen && (self.force || diff >= 5) {
                host.log(&format!(
                    "world: clock set to {:02}:{:02} (it was {:02}:{:02})",
                    h, m, gh, gm
                ));
            }
            self.paused = frozen;
        }
        self.force = false;
        if self.world.weather == 0 {
            return;
        }
        if self.world.weather != self.shown {
            self.weather_changes = self.weather_changes.wrapping_add(1);
            let blend = self.shown != 0
                && self.world.blend_s != 0
                && host.native_exists(K_SET_CURR_WEATHER_STATE);
            let suffix = if blend {
                format!(" over {} s", self.world.blend_s)
            } else {
                String::new()
            };
            host.log(&format!(
                "world: weather 0x{:08X}{}",
                self.world.weather, suffix
            ));
            if blend {
                self.blend = Blend {
                    from: self.shown,
                    to: self.world.weather,
                    since: now,
                    ms: self.world.blend_s as u64 * 1000,
                };
                self.shown = self.world.weather;
                return;
            }
            self.shown = self.world.weather;
            self.blend = Blend::default();
        }
        if self.blend.to == 0 && !host.say_weather(self.world.weather) {
            self.off("SET_WEATHER_TYPE", host);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEATHER_A: u32 = 0x1111_2222;
    const WEATHER_B: u32 = 0x3333_4444;

    struct Mock {
        sync: bool,
        id: i32,
        sent: Vec<(u8, Vec<u8>)>,
        logs: Vec<String>,
        ped_valid: bool,
        loading: bool,
        faded: bool,
        touched_ms: u64,
        natives: Vec<u64>,
        set_scale: Option<u16>,
        set_clock: Option<(i32, i32, i32)>,
        pause: Option<bool>,
        paused_calls: Vec<bool>,
        clock: Option<(i32, i32)>,
        say: Vec<u32>,
        blend: Vec<(u32, u32, f32)>,
        fail_scale: bool,
        fail_clock: bool,
        fail_pause: bool,
        fail_say: bool,
        fail_blend: bool,
        fail_clock_now: bool,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                sync: true,
                id: 1,
                sent: Vec::new(),
                logs: Vec::new(),
                ped_valid: true,
                loading: false,
                faded: true,
                touched_ms: 60000,
                natives: vec![K_SET_MS_PER_MINUTE, K_SET_CURR_WEATHER_STATE],
                set_scale: None,
                set_clock: None,
                pause: None,
                paused_calls: Vec::new(),
                clock: Some((0, 0)),
                say: Vec::new(),
                blend: Vec::new(),
                fail_scale: false,
                fail_clock: false,
                fail_pause: false,
                fail_say: false,
                fail_blend: false,
                fail_clock_now: false,
            }
        }
    }

    impl Host for Mock {
        fn world_sync(&mut self) -> bool {
            self.sync
        }
        fn my_id(&mut self) -> i32 {
            self.id
        }
        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.sent.push((kind, body.to_vec()));
        }
        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
        fn player_ped_valid(&mut self) -> bool {
            self.ped_valid
        }
        fn loading_screen_active(&mut self) -> bool {
            self.loading
        }
        fn screen_faded_in(&mut self) -> bool {
            self.faded
        }
        fn world_touched_ago_ms(&mut self) -> u64 {
            self.touched_ms
        }
        fn native_exists(&mut self, hash: u64) -> bool {
            self.natives.contains(&hash)
        }
        fn set_ms_per_minute(&mut self, scale: u16) -> bool {
            if self.fail_scale {
                return false;
            }
            self.set_scale = Some(scale);
            true
        }
        fn set_clock_time(&mut self, h: i32, m: i32, s: i32) -> bool {
            if self.fail_clock {
                return false;
            }
            self.set_clock = Some((h, m, s));
            true
        }
        fn pause_clock(&mut self, frozen: bool) -> bool {
            self.paused_calls.push(frozen);
            if self.fail_pause {
                return false;
            }
            self.pause = Some(frozen);
            true
        }
        fn clock_now(&mut self) -> Option<(i32, i32)> {
            if self.fail_clock_now {
                None
            } else {
                self.clock
            }
        }
        fn say_weather(&mut self, weather: u32) -> bool {
            if self.fail_say {
                return false;
            }
            self.say.push(weather);
            true
        }
        fn blend_weather(&mut self, from: u32, to: u32, share: f32) -> bool {
            if self.fail_blend {
                return false;
            }
            self.blend.push((from, to, share));
            true
        }
    }

    fn blob(hour: u8, min: u8, sec: u8, flags: u8, scale: u16, weather: u32, blend: u16) -> Vec<u8> {
        let mut b = vec![hour, min, sec, flags];
        b.extend_from_slice(&scale.to_le_bytes());
        b.extend_from_slice(&weather.to_le_bytes());
        b.extend_from_slice(&blend.to_le_bytes());
        b
    }

    #[test]
    fn hello_blob_validation_and_logs() {
        let mut host = Mock::new();
        let mut st = State::default();
        st.hello(&mut host);
        assert_eq!(host.sent, vec![(KIND_HELLO_WORLD, Vec::new())]);
        host.sent.clear();
        host.sync = false;
        st.hello(&mut host);
        assert!(host.sent.is_empty());
        host.sync = true;

        assert!(!st.on_blob(1, &[], 0, &mut host));
        assert!(st.on_blob(KIND_WORLD, &[1, 2, 3], 0, &mut host));
        assert!(!st.world.have);
        assert!(st.on_blob(KIND_WORLD, &[24, 0, 0, 0, 0, 0, 0, 0, 0, 0], 0, &mut host));
        assert!(!st.world.have);
        assert!(st.on_blob(KIND_WORLD, &[1, 60, 0, 0, 0, 0, 0, 0, 0, 0], 0, &mut host));
        assert!(st.on_blob(KIND_WORLD, &[1, 0, 60, 0, 0, 0, 0, 0, 0, 0], 0, &mut host));
        assert!(!st.world.have);

        let b = blob(13, 5, 30, 0, 2000, WEATHER_A, 4);
        assert!(st.on_blob(KIND_WORLD, &b, 1000, &mut host));
        assert!(st.world.have);
        assert_eq!(st.world.minute, 13.0 * 60.0 + 5.0 + 0.5);
        assert_eq!(st.world.ms_per_minute, 2000);
        assert_eq!(st.world.weather, WEATHER_A);
        assert_eq!(st.world.blend_s, 4);
        assert!(host.logs.iter().any(|l| l.contains("13:05, 2000 ms a game minute") && l.contains("weather 0x11112222") && l.contains("4 s")));
        let count = host.logs.len();
        assert!(st.on_blob(KIND_WORLD, &b, 2000, &mut host));
        assert_eq!(host.logs.len(), count);

        let b2 = blob(0, 1, 0, 2, 1500, WEATHER_A, 0);
        assert!(st.on_blob(KIND_WORLD, &b2, 3000, &mut host));
        assert!(st.world.no_clock);
        assert_eq!(st.world.ms_per_minute, 1500);
        assert_eq!(st.world.blend_s, 0);
        assert_eq!(st.applied_at, 0);
        assert!(host.logs.iter().any(|l| l.contains("none (each game keeps its own)")));
        assert_eq!(st.minute_now(9000), 5.0);
        assert_eq!(st.world.minute, 1.0);
        let still = blob(0, 1, 0, 1, 999, WEATHER_A, 0);
        assert!(st.on_blob(KIND_WORLD, &still, 3000, &mut host));
        assert!(!st.world.no_clock);
        assert_eq!(st.world.ms_per_minute, 0);

        let b3 = blob(1, 0, 0, 0, 100, WEATHER_A, 0);
        assert!(st.on_blob(KIND_WORLD, &b3, 0, &mut host));
        assert!((st.minute_now(50) - 60.5).abs() < 1e-9);
        let b4 = [1, 0, 0, 0, 100, 0, 0, 0, 0, 0];
        assert!(st.on_blob(KIND_WORLD, &b4, 0, &mut host));
        assert_eq!(st.world.weather, 0);
    }

    #[test]
    fn clock_applies_once_ready_and_pauses_when_frozen() {
        let mut host = Mock::new();
        let mut st = State::default();
        assert!(st.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 1000, 0, 0), 0, &mut host));
        st.ready_since = 1;
        host.clock = Some((1, 59));
        st.step(3001, &mut host);
        assert_eq!(host.set_clock, Some((2, 3, 0)));
        assert_eq!(host.set_scale, Some(1000));
        assert_eq!(host.pause, None);
        assert_eq!(st.clock_sets, 1);
        assert!(!st.force);
        assert_eq!(host.logs.iter().filter(|l| l.contains("world: clock set to")).count(), 1);

        host.clock = Some((2, 3));
        st.step(4001, &mut host);
        assert_eq!(host.set_clock, Some((2, 3, 0)));
        assert_eq!(st.clock_sets, 1);
        host.clock = Some((2, 0));
        st.step(5001, &mut host);
        assert_eq!(host.set_clock, Some((2, 5, 0)));
        assert_eq!(st.clock_sets, 2);
        host.clock = Some((23, 59));
        st.step(6001, &mut host);
        assert_eq!(host.set_clock, Some((2, 6, 0)));
        assert_eq!(st.clock_sets, 3);

        host.ped_valid = false;
        host.clock = Some((2, 2));
        st.step(7001, &mut host);
        assert_eq!(st.ready_since, 0);
        host.ped_valid = true;
        st.step(9001, &mut host);
        assert_eq!(st.ready_since, 9001);
        st.step(11001, &mut host);
        st.step(12001, &mut host);
        assert_eq!(host.set_clock, Some((2, 12, 0)));
        assert_eq!(st.clock_sets, 4);

        assert!(st.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 0, 0, 0), 13000, &mut host));
        st.step(13101, &mut host);
        assert_eq!(host.set_clock, Some((2, 0, 0)));
        assert_eq!(st.clock_sets, 4);
        assert_eq!(host.paused_calls, vec![true]);
        assert!(st.paused);

        host.fail_clock_now = true;
        st.step(14101, &mut host);
        assert!(st.broken);
        assert!(host.logs.iter().any(|l| l.contains("world: off: GET_CLOCK_HOURS failed")));
        let before = st.clock_sets;
        st.step(15101, &mut host);
        assert_eq!(st.clock_sets, before);

        let mut host2 = Mock::new();
        let mut st2 = State::default();
        st2.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 1000, 0, 0), 0, &mut host2);
        st2.ready_since = 1;
        host2.fail_clock = true;
        host2.clock = Some((2, 0));
        st2.step(3001, &mut host2);
        assert!(st2.broken);
        assert!(host2.logs.iter().any(|l| l.contains("world: off: a clock native failed")));

        let mut host3 = Mock::new();
        let mut st3 = State::default();
        st3.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 1000, 0, 0), 0, &mut host3);
        st3.ready_since = 1;
        host3.fail_scale = true;
        host3.clock = Some((2, 0));
        st3.step(3001, &mut host3);
        assert!(st3.broken);
        assert!(host3.set_clock.is_none());
    }

    #[test]
    fn no_clock_unpauses_and_reset_clears_world() {
        let mut host = Mock::new();
        let mut st = State::default();
        st.paused = true;
        st.force = false;
        st.on_blob(KIND_WORLD, &blob(0, 0, 0, 2, 2000, 0, 0), 0, &mut host);
        st.ready_since = 1;
        st.step(3100, &mut host);
        assert_eq!(host.paused_calls.last(), Some(&false));
        assert!(!st.paused);
        assert!(host.set_clock.is_none());

        let mut stale = State::default();
        stale.paused = true;
        stale.world.weather = WEATHER_A;
        stale.blend.to = WEATHER_B;
        stale.force = false;
        let mut host2 = Mock::new();
        stale.reset(&mut host2);
        assert!(host2.paused_calls.contains(&false));
        assert!(!stale.paused);
        assert!(!stale.world.have);
        assert_eq!(stale.blend, Blend::default());
        assert!(stale.force);
    }

    #[test]
    fn weather_blends_then_holds_and_handles_failures() {
        let mut host = Mock::new();
        let mut st = State::default();
        st.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 2000, WEATHER_A, 0), 0, &mut host);
        st.ready_since = 1;
        host.clock = Some((2, 0));
        st.step(3100, &mut host);
        assert_eq!(host.say, vec![WEATHER_A]);
        assert_eq!(st.shown, WEATHER_A);

        st.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 2000, WEATHER_B, 2), 4000, &mut host);
        st.step(7100, &mut host);
        assert_eq!(st.blend.from, WEATHER_A);
        assert_eq!(st.blend.to, WEATHER_B);
        assert_eq!(st.blend.ms, 2000);
        assert_eq!(st.shown, WEATHER_B);
        assert_eq!(st.weather_changes, 2);
        st.step(7600, &mut host);
        assert_eq!(host.blend.len(), 1);
        assert!((host.blend[0].2 - 0.25).abs() < 1e-6);
        st.step(9500, &mut host);
        assert_eq!(host.say.last(), Some(&WEATHER_B));
        assert_eq!(st.blend, Blend::default());

        host.fail_blend = true;
        st.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 2000, WEATHER_A, 5), 9000, &mut host);
        st.step(12100, &mut host);
        st.step(13101, &mut host);
        assert!(!st.broken);
        assert_eq!(st.world.blend_s, 0);
        assert_eq!(st.blend.ms, 0);
        assert!(host.logs.iter().any(|l| l.contains("SET_CURR_WEATHER_STATE failed")));
        st.step(14101, &mut host);
        assert_eq!(host.say.last(), Some(&WEATHER_A));

        host.fail_say = true;
        st.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 2000, WEATHER_B, 0), 15000, &mut host);
        st.step(17100, &mut host);
        assert!(st.broken);
        assert!(host.logs.iter().any(|l| l.contains("world: off: SET_WEATHER_TYPE failed")));

        let mut host2 = Mock::new();
        let mut st2 = State::default();
        st2.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 2000, WEATHER_A, 5), 0, &mut host2);
        st2.ready_since = 1;
        host2.clock = Some((2, 0));
        host2.natives.clear();
        st2.step(3100, &mut host2);
        assert_eq!(st2.shown, WEATHER_A);
        assert_eq!(st2.blend, Blend::default());
        assert_eq!(host2.say, vec![WEATHER_A]);
    }

    #[test]
    fn resource_yield_holds_and_releases_world() {
        let mut host = Mock::new();
        let mut st = State::default();
        st.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 2000, WEATHER_A, 0), 0, &mut host);
        st.ready_since = 1;
        host.clock = Some((2, 0));
        st.step(3100, &mut host);
        assert_eq!(host.say, vec![WEATHER_A]);

        host.touched_ms = 1000;
        st.step(4100, &mut host);
        assert!(st.yielded);
        assert_eq!(st.yields, 1);
        assert!(!st.broken);
        assert_eq!(st.blend, Blend::default());
        let logs = host.logs.len();
        st.step(5100, &mut host);
        assert_eq!(st.yields, 1);
        assert_eq!(host.logs.len(), logs);

        host.touched_ms = 60000;
        host.clock = Some((3, 0));
        st.step(14101, &mut host);
        assert!(!st.yielded);
        assert!(!st.force);
        assert_eq!(st.yields, 1);
        assert!(!st.paused);
        assert!(!st.broken);
        assert_eq!(host.paused_calls, vec![false]);
        assert_eq!(host.say, vec![WEATHER_A, WEATHER_A]);
        assert!(host.logs.iter().any(|l| l.contains("no resource set the time or weather for 10 s")));
    }

    #[test]
    fn minute_summary_reports_and_clears() {
        let mut host = Mock::new();
        let mut st = State::default();
        st.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 2000, WEATHER_A, 0), 0, &mut host);
        st.ready_since = 1;
        host.clock = Some((2, 0));
        st.step(3100, &mut host);
        st.step(4100, &mut host);
        st.step(7100, &mut host);
        assert!(host.logs.iter().any(|l| l.contains("world: weather 0x11112222")));
        st.clock_sets = 3;
        st.weather_changes = 2;
        st.yields = 1;
        st.sum_at = 100;
        st.applied_at = 0;
        st.force = false;
        st.step(60100, &mut host);
        assert_eq!(st.sum_at, 60100);
        assert!(host.logs.iter().any(|l| l.contains("last minute: clock set 3 times, weather changed 2 times, a resource took it and gave it back")));
        assert!(st.clock_sets <= 1 && st.weather_changes == 0 && st.yields == 0);
        st.sum_at = 0;
        st.yielded = true;
        st.clock_sets = 5;
        st.step(120200, &mut host);
        assert_eq!(st.sum_at, 120200);
        assert!(!host.logs.iter().any(|l| l.contains("a resource owns the world now")));
        assert!(st.clock_sets <= 1);
    }
}
