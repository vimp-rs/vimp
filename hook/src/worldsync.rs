use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use vimp_client::worldsync as ws;

const PLAYER_PED_ID: u64 = crate::api::PLAYER_PED_ID;
const GET_IS_LOADING_SCREEN_ACTIVE: u64 = 0x6F9A_64F3_8E2B_40A7;
const IS_SCREEN_FADED_IN: u64 = 0x0430_B50D_C806_5BD9;
const SET_CLOCK_TIME: u64 = 0x04D2_1127_C5AD_3A60;
const PAUSE_CLOCK: u64 = 0x6D40_C881_B2E5_A6F3;
const GET_CLOCK_HOURS: u64 = 0x3D4E_6E66_37D3_0DF7;
const GET_CLOCK_MINUTES: u64 = 0x47DC_2440_B1E9_DDCE;
const SET_WEATHER_TYPE: u64 = 0x01F6_A4A5_A6E8_B0E5;

pub trait Backend {
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn my_id(&mut self) -> i32;
    fn world_sync(&mut self) -> bool;
    fn world_touched_ago_ms(&mut self) -> u64;
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn log(&mut self, line: &str);

    fn player_ped_valid(&mut self) -> bool {
        self.call_native(PLAYER_PED_ID, &[])
            .is_some_and(|r| r[0] != 0 || r[1] != 0)
    }

    fn loading_screen_active(&mut self) -> bool {
        self.call_native(GET_IS_LOADING_SCREEN_ACTIVE, &[])
            .is_some_and(|r| r[0] & 0xFF != 0)
    }

    fn screen_faded_in(&mut self) -> bool {
        self.call_native(IS_SCREEN_FADED_IN, &[])
            .is_some_and(|r| r[0] & 0xFF != 0)
    }

    fn set_ms_per_minute(&mut self, scale: u16) -> bool {
        self.call_native(ws::K_SET_MS_PER_MINUTE, &[u64::from(scale)])
            .is_some()
    }

    fn set_clock_time(&mut self, h: i32, m: i32, s: i32) -> bool {
        let args = [h as u32 as u64, m as u32 as u64, s as u32 as u64, 0];
        self.call_native(SET_CLOCK_TIME, &args).is_some()
    }

    fn pause_clock(&mut self, frozen: bool) -> bool {
        self.call_native(PAUSE_CLOCK, &[u64::from(frozen), 0])
            .is_some()
    }

    fn clock_now(&mut self) -> Option<(i32, i32)> {
        let h = self.call_native(GET_CLOCK_HOURS, &[])?;
        let m = self.call_native(GET_CLOCK_MINUTES, &[])?;
        Some((h[0] as u32 as i32, m[0] as u32 as i32))
    }

    fn say_weather(&mut self, weather: u32) -> bool {
        let args = [
            u64::from(weather),
            1,
            0,
            1,
            u64::from(0.0f32.to_bits()),
            0,
            0,
        ];
        self.call_native(SET_WEATHER_TYPE, &args).is_some()
    }

    fn blend_weather(&mut self, from: u32, to: u32, share: f32) -> bool {
        let args = [
            u64::from(from),
            u64::from(to),
            u64::from(share.to_bits()),
            1,
        ];
        self.call_native(ws::K_SET_CURR_WEATHER_STATE, &args)
            .is_some()
    }
}

static WORLD_SYNC_ENABLED: AtomicBool = AtomicBool::new(true);

pub fn configure(world_sync: bool) {
    WORLD_SYNC_ENABLED.store(world_sync, Ordering::Relaxed);
}

pub fn configured() -> bool {
    WORLD_SYNC_ENABLED.load(Ordering::Relaxed)
}

pub struct ProdBackend;

impl Backend for ProdBackend {
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
        let mut inv = crate::session::app().invoker.lock().ok()?;
        if !inv.native_exists(id) {
            return None;
        }
        let ret = inv.invoke(id, args);
        if inv.last_fault() != 0 {
            return None;
        }
        let mut out = [0u64; 4];
        out.copy_from_slice(&ret[..4]);
        Some(out)
    }

    fn native_exists(&mut self, hash: u64) -> bool {
        crate::session::app()
            .invoker
            .lock()
            .ok()
            .is_some_and(|inv| inv.native_exists(hash))
    }

    fn my_id(&mut self) -> i32 {
        crate::session::app().my_id.load(Ordering::Relaxed)
    }

    fn world_sync(&mut self) -> bool {
        configured()
    }

    fn world_touched_ago_ms(&mut self) -> u64 {
        crate::session::app()
            .client
            .lock()
            .ok()
            .and_then(|client| {
                client
                    .link
                    .runtime()
                    .scripts()
                    .map(|scripts| scripts.world_touched_ago_ms())
            })
            .unwrap_or(u64::MAX)
    }

    fn send_blob(&mut self, kind: u8, body: &[u8]) {
        if let Ok(mut out) = crate::session::app().script_out.lock() {
            out.push((kind, body.to_vec()));
        }
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
    }
}

pub struct Host<'a, B: Backend> {
    backend: &'a mut B,
}

impl<'a, B: Backend> Host<'a, B> {
    pub fn new(backend: &'a mut B) -> Self {
        Host { backend }
    }
}

impl<B: Backend> ws::Host for Host<'_, B> {
    fn world_sync(&mut self) -> bool {
        self.backend.world_sync()
    }

    fn my_id(&mut self) -> i32 {
        self.backend.my_id()
    }

    fn send_blob(&mut self, kind: u8, body: &[u8]) {
        self.backend.send_blob(kind, body);
    }

    fn log(&mut self, line: &str) {
        self.backend.log(line);
    }

    fn player_ped_valid(&mut self) -> bool {
        self.backend.player_ped_valid()
    }

    fn loading_screen_active(&mut self) -> bool {
        self.backend.loading_screen_active()
    }

    fn screen_faded_in(&mut self) -> bool {
        self.backend.screen_faded_in()
    }

    fn world_touched_ago_ms(&mut self) -> u64 {
        self.backend.world_touched_ago_ms()
    }

    fn native_exists(&mut self, hash: u64) -> bool {
        self.backend.native_exists(hash)
    }

    fn set_ms_per_minute(&mut self, scale: u16) -> bool {
        self.backend.set_ms_per_minute(scale)
    }

    fn set_clock_time(&mut self, h: i32, m: i32, s: i32) -> bool {
        self.backend.set_clock_time(h, m, s)
    }

    fn pause_clock(&mut self, frozen: bool) -> bool {
        self.backend.pause_clock(frozen)
    }

    fn clock_now(&mut self) -> Option<(i32, i32)> {
        self.backend.clock_now()
    }

    fn say_weather(&mut self, weather: u32) -> bool {
        self.backend.say_weather(weather)
    }

    fn blend_weather(&mut self, from: u32, to: u32, share: f32) -> bool {
        self.backend.blend_weather(from, to, share)
    }
}

static STATE: Mutex<Option<ws::State>> = Mutex::new(None);

#[cfg(test)]
static TEST_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub(crate) fn lock_tests() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn with_state<R>(f: impl FnOnce(&mut ws::State, &mut Host<'_, ProdBackend>) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(ws::State::default);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    f(state, &mut host)
}

pub fn hello() {
    with_state(|state, host| state.hello(host));
}

pub fn receive(kind: u8, body: &[u8], now: u64) -> bool {
    with_state(|state, host| state.on_blob(kind, body, now, host))
}

pub fn step(now: u64) {
    with_state(|state, host| state.step(now, host));
}

pub fn reset() {
    with_state(|state, host| state.reset(host));
}

pub fn has_world() -> bool {
    with_state(|state, _| state.world.have)
}

pub fn broken() -> bool {
    with_state(|state, _| state.broken)
}

pub fn paused() -> bool {
    with_state(|state, _| state.paused)
}

pub fn shown() -> u32 {
    with_state(|state, _| state.shown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use vimp_client::worldsync::{Blend, KIND_HELLO_WORLD, KIND_WORLD};

    const WEATHER_A: u32 = 0x1111_2222;
    const WEATHER_B: u32 = 0x3333_4444;

    struct Mock {
        id: i32,
        sync: bool,
        touched_ms: u64,
        player: (u64, u64),
        loading: bool,
        faded: bool,
        hours: i32,
        minutes: i32,
        sent: Vec<(u8, Vec<u8>)>,
        logs: Vec<String>,
        natives: BTreeSet<u64>,
        faults: BTreeSet<u64>,
        calls: Vec<(u64, Vec<u64>)>,
    }

    impl Mock {
        fn new() -> Self {
            let mut natives = BTreeSet::new();
            natives.insert(ws::K_SET_MS_PER_MINUTE);
            natives.insert(ws::K_SET_CURR_WEATHER_STATE);
            Mock {
                id: 1,
                sync: true,
                touched_ms: 60000,
                player: (0xAA, 0xBB),
                loading: false,
                faded: true,
                hours: 0,
                minutes: 0,
                sent: Vec::new(),
                logs: Vec::new(),
                natives,
                faults: BTreeSet::new(),
                calls: Vec::new(),
            }
        }

        fn last_args(&self, id: u64) -> Vec<u64> {
            self.calls
                .iter()
                .rev()
                .find(|(call, _)| *call == id)
                .map(|(_, args)| args.clone())
                .unwrap_or_default()
        }

        fn count_calls(&self, id: u64) -> usize {
            self.calls.iter().filter(|(call, _)| *call == id).count()
        }
    }

    impl Backend for Mock {
        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.calls.push((id, args.to_vec()));
            if self.faults.contains(&id) {
                return None;
            }
            match id {
                PLAYER_PED_ID => Some([self.player.0, self.player.1, 0, 0]),
                GET_IS_LOADING_SCREEN_ACTIVE => Some([u64::from(self.loading), 0, 0, 0]),
                IS_SCREEN_FADED_IN => Some([u64::from(self.faded), 0, 0, 0]),
                GET_CLOCK_HOURS => Some([self.hours as u32 as u64, 0, 0, 0]),
                GET_CLOCK_MINUTES => Some([self.minutes as u32 as u64, 0, 0, 0]),
                _ => Some([0; 4]),
            }
        }

        fn native_exists(&mut self, hash: u64) -> bool {
            self.natives.contains(&hash)
        }

        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn world_sync(&mut self) -> bool {
            self.sync
        }

        fn world_touched_ago_ms(&mut self) -> u64 {
            self.touched_ms
        }

        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.sent.push((kind, body.to_vec()));
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    fn blob(
        hour: u8,
        min: u8,
        sec: u8,
        flags: u8,
        scale: u16,
        weather: u32,
        blend: u16,
    ) -> Vec<u8> {
        let mut b = vec![hour, min, sec, flags];
        b.extend_from_slice(&scale.to_le_bytes());
        b.extend_from_slice(&weather.to_le_bytes());
        b.extend_from_slice(&blend.to_le_bytes());
        b
    }

    #[test]
    fn default_backend_maps_natives_args_and_faults() {
        let mut b = Mock::new();
        b.natives.remove(&ws::K_SET_CURR_WEATHER_STATE);
        assert!(b.native_exists(ws::K_SET_MS_PER_MINUTE));
        assert!(!b.native_exists(ws::K_SET_CURR_WEATHER_STATE));

        assert!(b.player_ped_valid());
        assert_eq!(b.last_args(PLAYER_PED_ID), Vec::<u64>::new());
        b.player = (0, 0);
        assert!(!b.player_ped_valid());
        b.player = (0, 0x10);
        assert!(b.player_ped_valid());
        b.player = (0xAA, 0xBB);
        b.faults.insert(PLAYER_PED_ID);
        assert!(!b.player_ped_valid());
        b.faults.remove(&PLAYER_PED_ID);

        assert!(!b.loading_screen_active());
        b.loading = true;
        assert!(b.loading_screen_active());
        b.faults.insert(GET_IS_LOADING_SCREEN_ACTIVE);
        assert!(!b.loading_screen_active());
        b.faults.remove(&GET_IS_LOADING_SCREEN_ACTIVE);
        b.loading = false;

        assert!(b.screen_faded_in());
        b.faded = false;
        assert!(!b.screen_faded_in());
        b.faults.insert(IS_SCREEN_FADED_IN);
        assert!(!b.screen_faded_in());
        b.faults.remove(&IS_SCREEN_FADED_IN);
        b.faded = true;

        b.hours = 7;
        b.minutes = 42;
        assert_eq!(b.clock_now(), Some((7, 42)));
        assert_eq!(b.last_args(GET_CLOCK_HOURS), Vec::<u64>::new());
        assert_eq!(b.last_args(GET_CLOCK_MINUTES), Vec::<u64>::new());
        b.faults.insert(GET_CLOCK_HOURS);
        assert_eq!(b.clock_now(), None);
        b.faults.remove(&GET_CLOCK_HOURS);
        b.faults.insert(GET_CLOCK_MINUTES);
        assert_eq!(b.clock_now(), None);
        b.faults.remove(&GET_CLOCK_MINUTES);

        assert!(b.set_ms_per_minute(1500));
        assert_eq!(b.last_args(ws::K_SET_MS_PER_MINUTE), vec![1500]);
        b.faults.insert(ws::K_SET_MS_PER_MINUTE);
        assert!(!b.set_ms_per_minute(1500));
        b.faults.remove(&ws::K_SET_MS_PER_MINUTE);

        assert!(b.set_clock_time(13, 5, 30));
        assert_eq!(b.last_args(SET_CLOCK_TIME), vec![13, 5, 30, 0]);
        b.faults.insert(SET_CLOCK_TIME);
        assert!(!b.set_clock_time(13, 5, 30));
        b.faults.remove(&SET_CLOCK_TIME);

        assert!(b.pause_clock(true));
        assert_eq!(b.last_args(PAUSE_CLOCK), vec![1, 0]);
        assert!(b.pause_clock(false));
        assert_eq!(b.last_args(PAUSE_CLOCK), vec![0, 0]);
        b.faults.insert(PAUSE_CLOCK);
        assert!(!b.pause_clock(true));
        b.faults.remove(&PAUSE_CLOCK);

        assert!(b.say_weather(WEATHER_A));
        assert_eq!(
            b.last_args(SET_WEATHER_TYPE),
            vec![u64::from(WEATHER_A), 1, 0, 1, 0, 0, 0]
        );
        b.faults.insert(SET_WEATHER_TYPE);
        assert!(!b.say_weather(WEATHER_A));
        b.faults.remove(&SET_WEATHER_TYPE);

        assert!(b.blend_weather(WEATHER_A, WEATHER_B, 0.25));
        assert_eq!(
            b.last_args(ws::K_SET_CURR_WEATHER_STATE),
            vec![
                u64::from(WEATHER_A),
                u64::from(WEATHER_B),
                u64::from(0.25f32.to_bits()),
                1,
            ]
        );
        b.faults.insert(ws::K_SET_CURR_WEATHER_STATE);
        assert!(!b.blend_weather(WEATHER_A, WEATHER_B, 0.25));
    }

    #[test]
    fn host_delegates_every_call() {
        let mut b = Mock::new();
        b.id = 9;
        b.touched_ms = 1234;
        b.hours = 3;
        b.minutes = 4;
        {
            let mut h = Host::new(&mut b);
            assert_eq!(ws::Host::my_id(&mut h), 9);
            assert!(ws::Host::world_sync(&mut h));
            assert_eq!(ws::Host::world_touched_ago_ms(&mut h), 1234);
            assert!(ws::Host::player_ped_valid(&mut h));
            assert!(!ws::Host::loading_screen_active(&mut h));
            assert!(ws::Host::screen_faded_in(&mut h));
            assert!(ws::Host::native_exists(&mut h, ws::K_SET_MS_PER_MINUTE));
            assert!(!ws::Host::native_exists(&mut h, 7));
            assert!(ws::Host::set_ms_per_minute(&mut h, 1000));
            assert!(ws::Host::set_clock_time(&mut h, 3, 4, 5));
            assert!(ws::Host::pause_clock(&mut h, true));
            assert_eq!(ws::Host::clock_now(&mut h), Some((3, 4)));
            assert!(ws::Host::say_weather(&mut h, WEATHER_A));
            assert!(ws::Host::blend_weather(&mut h, WEATHER_A, WEATHER_B, 0.5));
            ws::Host::send_blob(&mut h, 41, &[1, 2, 3]);
            ws::Host::log(&mut h, "line");
        }
        assert_eq!(b.sent, vec![(41, vec![1, 2, 3])]);
        assert_eq!(b.logs, vec!["line".to_string()]);
        assert_eq!(b.last_args(ws::K_SET_MS_PER_MINUTE), vec![1000]);
        assert_eq!(b.last_args(SET_CLOCK_TIME), vec![3, 4, 5, 0]);
        assert_eq!(b.last_args(PAUSE_CLOCK), vec![1, 0]);
        assert_eq!(
            b.last_args(ws::K_SET_CURR_WEATHER_STATE),
            vec![
                u64::from(WEATHER_A),
                u64::from(WEATHER_B),
                u64::from(0.5f32.to_bits()),
                1,
            ]
        );
    }

    #[test]
    fn hello_blob_validation_and_logs() {
        let mut b = Mock::new();
        let mut st = ws::State::default();
        {
            let mut h = Host::new(&mut b);
            st.hello(&mut h);
        }
        assert_eq!(b.sent, vec![(KIND_HELLO_WORLD, Vec::new())]);
        b.sent.clear();
        b.sync = false;
        {
            let mut h = Host::new(&mut b);
            st.hello(&mut h);
            assert!(h.backend.sent.is_empty());
            assert!(!st.on_blob(1, &[], 0, &mut h));
            assert!(st.on_blob(KIND_WORLD, &[1, 2, 3], 0, &mut h));
            assert!(!st.world.have);
            assert!(st.on_blob(KIND_WORLD, &[24, 0, 0, 0, 0, 0, 0, 0, 0, 0], 0, &mut h));
            assert!(st.on_blob(KIND_WORLD, &[1, 60, 0, 0, 0, 0, 0, 0, 0, 0], 0, &mut h));
            assert!(st.on_blob(KIND_WORLD, &[1, 0, 60, 0, 0, 0, 0, 0, 0, 0], 0, &mut h));
            assert!(!st.world.have);

            let world_blob = blob(13, 5, 30, 0, 2000, WEATHER_A, 4);
            assert!(st.on_blob(KIND_WORLD, &world_blob, 1000, &mut h));
            assert!(st.world.have);
            assert_eq!(st.applied_at, 0);
            assert_eq!(st.world.at, 1000);
            assert_eq!(st.world.minute, 13.0 * 60.0 + 5.0 + 0.5);
            assert_eq!(st.world.ms_per_minute, 2000);
            assert_eq!(st.world.weather, WEATHER_A);
            assert_eq!(st.world.blend_s, 4);
            assert_eq!(
                h.backend.logs.last().map(String::as_str),
                Some(
                    "world: the server's clock 13:05, 2000 ms a game minute, weather 0x11112222 (a change takes 4 s) (world_sync=0: not applied)"
                )
            );
        }
        b.sync = true;
        let log_count = b.logs.len();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_blob(KIND_WORLD, &blob(13, 5, 30, 0, 2000, WEATHER_A, 4), 2000, &mut h));
            assert_eq!(h.backend.logs.len(), log_count);
            assert!(st.on_blob(KIND_WORLD, &blob(0, 1, 0, 2, 1500, WEATHER_A, 0), 3000, &mut h));
            assert_eq!(
                h.backend.logs.last().map(String::as_str),
                Some(
                    "world: the server's clock none (each game keeps its own), weather 0x11112222 (a change takes 0 s)"
                )
            );
            assert!(st.world.no_clock);
            assert_eq!(st.world.ms_per_minute, 1500);
            assert_eq!(st.minute_now(9000), 5.0);
            let still = blob(0, 1, 0, 1, 999, WEATHER_A, 0);
            assert!(st.on_blob(KIND_WORLD, &still, 3000, &mut h));
            assert!(!st.world.no_clock);
            assert_eq!(st.world.ms_per_minute, 0);
            assert_eq!(
                h.backend.logs.last().map(String::as_str),
                Some(
                    "world: the server's clock 0:01, stands still, weather 0x11112222 (a change takes 0 s)"
                )
            );
            assert!(st.on_blob(KIND_WORLD, &[1, 0, 0, 0, 100, 0, 0, 0, 0, 0], 0, &mut h));
            assert_eq!(st.world.weather, 0);
            assert_eq!(st.world.blend_s, 0);
            assert!((st.minute_now(50) - 60.5).abs() < 1e-9);
        }
    }

    #[test]
    fn step_applies_clock_pauses_and_latches_faults() {
        let mut b = Mock::new();
        let mut st = ws::State::default();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 1000, 0, 0), 0, &mut h));
            st.ready_since = 1;
            h.backend.hours = 1;
            h.backend.minutes = 59;
            st.step(3001, &mut h);

            assert_eq!(h.backend.last_args(SET_CLOCK_TIME), vec![2, 3, 0, 0]);
            assert_eq!(h.backend.last_args(ws::K_SET_MS_PER_MINUTE), vec![1000]);
            assert_eq!(h.backend.count_calls(PAUSE_CLOCK), 0);
            assert_eq!(st.clock_sets, 1);
            assert!(!st.force);
            assert_eq!(
                h.backend.logs.last().map(String::as_str),
                Some("world: clock set to 02:03 (it was 01:59)")
            );

            h.backend.hours = 2;
            h.backend.minutes = 3;
            st.step(4001, &mut h);
            assert_eq!(h.backend.last_args(SET_CLOCK_TIME), vec![2, 3, 0, 0]);
            assert_eq!(st.clock_sets, 1);

            h.backend.hours = 2;
            h.backend.minutes = 0;
            st.step(5001, &mut h);
            assert_eq!(h.backend.last_args(SET_CLOCK_TIME), vec![2, 5, 0, 0]);
            assert_eq!(st.clock_sets, 2);

            h.backend.hours = 23;
            h.backend.minutes = 59;
            st.step(6001, &mut h);
            assert_eq!(h.backend.last_args(SET_CLOCK_TIME), vec![2, 6, 0, 0]);
            assert_eq!(st.clock_sets, 3);

            h.backend.faded = false;
            st.step(7001, &mut h);
            assert_eq!(st.ready_since, 0);
            h.backend.faded = true;
            st.step(9001, &mut h);
            assert_eq!(st.ready_since, 9001);
            st.step(11001, &mut h);
            st.step(12001, &mut h);
            assert_eq!(h.backend.last_args(SET_CLOCK_TIME), vec![2, 12, 0, 0]);
            assert_eq!(st.clock_sets, 4);

            assert!(st.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 0, 0, 0), 13000, &mut h));
            st.step(13101, &mut h);
            assert_eq!(h.backend.last_args(SET_CLOCK_TIME), vec![2, 0, 0, 0]);
            assert_eq!(st.clock_sets, 4);
            assert_eq!(h.backend.last_args(PAUSE_CLOCK), vec![1, 0]);
            assert_eq!(h.backend.count_calls(PAUSE_CLOCK), 1);
            assert!(st.paused);

            h.backend.faults.insert(GET_CLOCK_HOURS);
            st.step(14101, &mut h);
            assert!(st.broken);
            assert_eq!(st.clock_sets, 4);
            assert_eq!(
                h.backend.logs.last().map(String::as_str),
                Some("world: off: GET_CLOCK_HOURS failed (guarded)")
            );
        }

        let mut b2 = Mock::new();
        let mut st2 = ws::State::default();
        {
            let mut h = Host::new(&mut b2);
            st2.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 1000, 0, 0), 0, &mut h);
            st2.ready_since = 1;
            h.backend.hours = 2;
            h.backend.minutes = 0;
            h.backend.faults.insert(SET_CLOCK_TIME);
            st2.step(3001, &mut h);
            assert!(st2.broken);
            assert_eq!(
                h.backend.logs.last().map(String::as_str),
                Some("world: off: a clock native failed (guarded)")
            );
        }

        let mut b3 = Mock::new();
        let mut st3 = ws::State::default();
        {
            let mut h = Host::new(&mut b3);
            st3.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 1000, 0, 0), 0, &mut h);
            st3.ready_since = 1;
            h.backend.hours = 2;
            h.backend.minutes = 0;
            h.backend.faults.insert(ws::K_SET_MS_PER_MINUTE);
            st3.step(3001, &mut h);
            assert!(st3.broken);
            assert_eq!(h.backend.count_calls(SET_CLOCK_TIME), 0);
            assert_eq!(
                h.backend.logs.last().map(String::as_str),
                Some("world: off: a clock native failed (guarded)")
            );
        }
    }

    #[test]
    fn weather_blends_blend_failure_and_resource_yield() {
        let mut b = Mock::new();
        let mut st = ws::State::default();
        {
            let mut h = Host::new(&mut b);
            st.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 2000, WEATHER_A, 0), 0, &mut h);
            st.ready_since = 1;
            h.backend.hours = 2;
            h.backend.minutes = 0;
            st.step(3100, &mut h);
            assert_eq!(h.backend.last_args(SET_WEATHER_TYPE)[0], u64::from(WEATHER_A));
            assert_eq!(h.backend.count_calls(SET_WEATHER_TYPE), 1);
            assert_eq!(st.shown, WEATHER_A);

            st.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 2000, WEATHER_B, 2), 4000, &mut h);
            st.step(7100, &mut h);
            assert_eq!(st.blend.from, WEATHER_A);
            assert_eq!(st.blend.to, WEATHER_B);
            assert_eq!(st.blend.since, 7100);
            assert_eq!(st.blend.ms, 2000);
            assert_eq!(st.shown, WEATHER_B);
            assert_eq!(
                h.backend.logs
                    .iter()
                    .rev()
                    .find(|l| l.starts_with("world: weather"))
                    .map(String::as_str),
                Some("world: weather 0x33334444 over 2 s")
            );
            st.step(7600, &mut h);
            assert_eq!(
                h.backend.last_args(ws::K_SET_CURR_WEATHER_STATE),
                vec![
                    u64::from(WEATHER_A),
                    u64::from(WEATHER_B),
                    u64::from(0.25f32.to_bits()),
                    1,
                ]
            );
            st.step(9500, &mut h);
            assert_eq!(h.backend.last_args(SET_WEATHER_TYPE)[0], u64::from(WEATHER_B));
            assert_eq!(st.blend, Blend::default());

            h.backend.faults.insert(ws::K_SET_CURR_WEATHER_STATE);
            st.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 2000, WEATHER_A, 5), 9000, &mut h);
            st.step(12100, &mut h);
            assert_eq!(st.blend.ms, 5000);
            st.step(13101, &mut h);
            assert!(!st.broken);
            assert_eq!(st.world.blend_s, 0);
            assert_eq!(st.blend.ms, 0);
            assert!(h
                .backend
                .logs
                .iter()
                .any(|l| l.contains("SET_CURR_WEATHER_STATE failed (guarded)")));
            st.step(14101, &mut h);
            assert_eq!(h.backend.last_args(SET_WEATHER_TYPE)[0], u64::from(WEATHER_A));

            h.backend.touched_ms = 1000;
            st.step(15101, &mut h);
            assert!(st.yielded);
            assert_eq!(st.yields, 1);
            assert_eq!(
                h.backend.logs.last().map(String::as_str),
                Some("world: a resource sets the time or weather: it wins here (the server's clock waits)")
            );
            let logs = h.backend.logs.len();
            st.step(16101, &mut h);
            assert_eq!(st.yields, 1);
            assert_eq!(h.backend.logs.len(), logs);

            h.backend.touched_ms = 60000;
            h.backend.hours = 3;
            h.backend.minutes = 0;
            st.step(25101, &mut h);
            assert!(!st.yielded);
            assert!(!st.force);
            assert_eq!(st.yields, 1);
            assert!(!st.paused);
            assert!(!st.broken);
            assert_eq!(h.backend.last_args(PAUSE_CLOCK), vec![0, 0]);
            assert_eq!(
                h.backend.logs
                    .iter()
                    .rev()
                    .find(|l| l.starts_with("world: no resource"))
                    .map(String::as_str),
                Some(
                    "world: no resource set the time or weather for 10 s: the server's clock again"
                )
            );
            assert_eq!(h.backend.count_calls(SET_WEATHER_TYPE), 6);
        }
    }

    #[test]
    fn minute_summary_no_clock_and_reset() {
        let mut b = Mock::new();
        let mut st = ws::State::default();
        {
            let mut h = Host::new(&mut b);
            st.on_blob(KIND_WORLD, &blob(2, 0, 0, 0, 2000, WEATHER_A, 0), 0, &mut h);
            st.ready_since = 1;
            h.backend.hours = 2;
            h.backend.minutes = 0;
            st.step(3100, &mut h);
            st.clock_sets = 3;
            st.weather_changes = 2;
            st.yields = 1;
            st.sum_at = 100;
            st.applied_at = 0;
            st.force = false;
            h.backend.hours = 2;
            h.backend.minutes = 0;
            st.step(60100, &mut h);
            assert_eq!(st.sum_at, 60100);
            assert!(h.backend.logs.iter().any(|l| l
                == "world: last minute: clock set 3 times, weather changed 2 times, a resource took it and gave it back"));
            assert!(st.clock_sets <= 1);
            assert_eq!(st.weather_changes, 0);
            assert_eq!(st.yields, 0);
        }

        let mut b2 = Mock::new();
        let mut st2 = ws::State::default();
        {
            let mut h = Host::new(&mut b2);
            st2.paused = true;
            st2.force = false;
            assert!(st2.on_blob(KIND_WORLD, &blob(0, 0, 0, 2, 2000, 0, 0), 0, &mut h));
            st2.ready_since = 1;
            st2.step(3100, &mut h);
            assert!(!st2.paused);
            assert_eq!(h.backend.last_args(PAUSE_CLOCK), vec![0, 0]);
            assert_eq!(h.backend.count_calls(SET_CLOCK_TIME), 0);
            st2.reset(&mut h);
            assert!(!st2.world.have);
            assert_eq!(st2.blend, Blend::default());
            assert!(st2.force);

            st2.paused = true;
            st2.world.have = true;
            st2.world.weather = WEATHER_A;
            st2.blend.to = WEATHER_B;
            st2.force = false;
            st2.reset(&mut h);
            assert!(!st2.paused);
            assert_eq!(h.backend.last_args(PAUSE_CLOCK), vec![0, 0]);
            assert!(!st2.world.have);
            assert_eq!(st2.blend, Blend::default());
            assert!(st2.force);
        }
    }

    #[test]
    fn global_reset_clears_world_and_keeps_broken_latch() {
        let _guard = lock_tests();
        reset_for_tests();
        configure(false);
        assert!(!configured());
        configure(true);
        assert!(configured());
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let mut state = ws::State::default();
            state.world.have = true;
            state.world.weather = WEATHER_A;
            state.blend = Blend {
                from: WEATHER_A,
                to: WEATHER_B,
                since: 10,
                ms: 2000,
            };
            state.force = false;
            state.broken = true;
            state.yielded = true;
            state.shown = WEATHER_A;
            state.paused = false;
            *guard = Some(state);
        }
        assert!(has_world());
        assert!(broken());
        assert_eq!(shown(), WEATHER_A);
        reset();
        assert!(!has_world());
        assert!(broken());
        assert_eq!(shown(), WEATHER_A);
        assert!(!paused());
        let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let state = guard.as_ref().unwrap();
        assert_eq!(state.blend, Blend::default());
        assert!(state.force);
        assert!(state.yielded);
        assert!(state.broken);
        assert_eq!(state.shown, WEATHER_A);
        drop(guard);
        reset_for_tests();
        configure(true);
    }
}
