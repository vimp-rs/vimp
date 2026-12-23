use std::sync::Mutex;

use vimp_client::RuntimeConfig;

use crate::api::{GET_ID_OF_THIS_THREAD, KNOWN_BUILD};
use crate::natives::{Invoker, NATIVE_RET_CELLS};

pub const SET_THIS_SCRIPT_CAN_BE_PAUSED: u64 = 0x8609_15E7_CDEA_C891;
pub const SET_GAME_PAUSED: u64 = 0xD74E_21B5_0513_F772;
pub const GET_GAME_TIMER: u64 = 0x582C_0998_B098_1713;

const PAUSE_BITS_RVA: usize = 0x2226990;
const SCRIPT_PAUSE_RVA: usize = 0x2226A50;
const REQUESTS_RVA: usize = 0x74462F0;
const BITS_WAS: [u8; 10] = [0x08, 0x0D, 0xE2, 0xF8, 0x21, 0x05, 0xC3, 0xCC, 0xCC, 0xCC];
const BITS_NEW: [u8; 10] = [0x80, 0xE1, 0xFF, 0x08, 0x0D, 0xDF, 0xF8, 0x21, 0x05, 0xC3];
const SCRIPT_WAS: [u8; 15] = [
    0xC6, 0x05, 0x23, 0xF8, 0x21, 0x05, 0x01, 0xC6, 0x05, 0x1D, 0xF8, 0x21, 0x05, 0x00, 0xC3,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchEvent {
    None,
    Stopped,
    Going,
    Slept,
}

#[derive(Debug, Clone)]
pub struct Watch {
    stop_ms: u64,
    slept_ms: u64,
    have: bool,
    last_game: i64,
    last_wall: u64,
    still_since: u64,
    paused: bool,
    paused_at: u64,
    gap_ms: u64,
    game_ms: i64,
}

impl Default for Watch {
    fn default() -> Self {
        Watch {
            stop_ms: 300,
            slept_ms: 1000,
            have: false,
            last_game: 0,
            last_wall: 0,
            still_since: 0,
            paused: false,
            paused_at: 0,
            gap_ms: 0,
            game_ms: 0,
        }
    }
}

impl Watch {
    pub fn feed(&mut self, wall: u64, game: i64) -> WatchEvent {
        if !self.have {
            self.have = true;
            self.last_game = game;
            self.last_wall = wall;
            return WatchEvent::None;
        }
        let dw = wall.saturating_sub(self.last_wall);
        let dg = game - self.last_game;
        let before = self.last_wall;
        self.last_game = game;
        self.last_wall = wall;
        if dw == 0 {
            return WatchEvent::None;
        }
        if dw >= self.slept_ms && dg.saturating_mul(4) < dw as i64 {
            self.gap_ms = dw;
            self.game_ms = dg;
            self.still_since = 0;
            if self.paused {
                self.paused = false;
            }
            return WatchEvent::Slept;
        }
        if dg.saturating_mul(10) > dw as i64 {
            self.still_since = 0;
            if self.paused {
                self.paused = false;
                return WatchEvent::Going;
            }
            return WatchEvent::None;
        }
        if self.still_since == 0 {
            self.still_since = before;
        }
        if !self.paused && wall.saturating_sub(self.still_since) >= self.stop_ms {
            self.paused = true;
            self.paused_at = self.still_since;
            return WatchEvent::Stopped;
        }
        WatchEvent::None
    }
}

#[derive(Debug, Clone)]
struct Block {
    state: i8,
    on: bool,
    bits: usize,
    script: usize,
    requests: usize,
    asks: u32,
    asking: bool,
    asked_at: u64,
}

impl Default for Block {
    fn default() -> Self {
        Block {
            state: 0,
            on: false,
            bits: 0,
            script: 0,
            requests: 0,
            asks: 0,
            asking: false,
            asked_at: 0,
        }
    }
}

fn bytes_eq(at: usize, want: &[u8]) -> bool {
    if at == 0 {
        return false;
    }
    let matched = std::cell::Cell::new(false);
    let result = crate::natives::guard_call(|| {
        let got = unsafe { std::slice::from_raw_parts(at as *const u8, want.len()) };
        matched.set(got == want);
    });
    result.is_ok() && matched.get()
}

fn read_u32(at: usize) -> Option<u32> {
    if at == 0 {
        return None;
    }
    let value = std::cell::Cell::new(0u32);
    let result = crate::natives::guard_call(|| {
        value.set(unsafe { std::ptr::read_volatile(at as *const u32) });
    });
    result.ok().map(|_| value.get())
}

#[cfg(windows)]
fn write_code(at: usize, bytes: &[u8]) -> bool {
    use std::ffi::c_void;
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_EXECUTE_READWRITE};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    if at == 0 || bytes.is_empty() {
        return false;
    }
    let mut old = 0u32;
    let changed = unsafe {
        VirtualProtect(
            at as *const c_void,
            bytes.len(),
            PAGE_EXECUTE_READWRITE,
            &mut old,
        )
    };
    if changed == 0 {
        return false;
    }
    let copied = crate::natives::guard_call(|| unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
    })
    .is_ok();
    unsafe {
        VirtualProtect(at as *const c_void, bytes.len(), old, &mut old);
    }
    if copied {
        unsafe {
            FlushInstructionCache(GetCurrentProcess(), at as *const c_void, bytes.len());
        }
    }
    copied
}

#[cfg(not(windows))]
fn write_code(_at: usize, _bytes: &[u8]) -> bool {
    false
}

impl Block {
    fn prepare_image(
        &mut self,
        base: usize,
        build: u32,
        log: &mut dyn FnMut(&str),
    ) {
        if base == 0 {
            self.prepare_layout(0, 0, 0, build, log);
        } else {
            self.prepare_layout(
                base.wrapping_add(PAUSE_BITS_RVA),
                base.wrapping_add(SCRIPT_PAUSE_RVA),
                base.wrapping_add(REQUESTS_RVA),
                build,
                log,
            );
        }
    }

    fn prepare_layout(
        &mut self,
        bits: usize,
        script: usize,
        requests: usize,
        build: u32,
        log: &mut dyn FnMut(&str),
    ) {
        self.state = -1;
        if build != KNOWN_BUILD {
            log("pause: pause_block: not game build 1.0.2.1: the game's pause is left as it is");
            return;
        }
        if bits == 0 || script == 0 || requests == 0 {
            log("pause: pause_block: no game image: the game's pause is left as it is");
            return;
        }
        let bits_ok = bytes_eq(bits, &BITS_WAS) || bytes_eq(bits, &BITS_NEW[..2]);
        if !bits_ok || !bytes_eq(script, &SCRIPT_WAS) {
            let which = if bits_ok { "script pause" } else { "pause bits" };
            log(&format!(
                "pause: pause_block: the game's pause code is not as expected ({which}): left as it is"
            ));
            return;
        }
        if !bytes_eq(bits, &BITS_NEW[..2]) && !write_code(bits, &BITS_NEW) {
            log("pause: pause_block: could not write the game's pause code: left as it is");
            return;
        }
        self.bits = bits;
        self.script = script;
        self.requests = requests;
        self.state = 1;
        log(&format!(
            "pause: pause_block: ready (the game's pause requests at game+0x{PAUSE_BITS_RVA:X}, its script pause at game+0x{SCRIPT_PAUSE_RVA:X})"
        ));
    }

    fn set_block(&mut self, on: bool, log: &mut dyn FnMut(&str)) {
        if self.state != 1 || on == self.on {
            return;
        }
        let mask = if on { 0xFE } else { 0xFF };
        let first = if on { 0xC3 } else { 0xC6 };
        if !write_code(self.bits + 2, &[mask]) || !write_code(self.script, &[first]) {
            self.state = -1;
            log("pause: pause_block: could not write the game's pause code: left as it is from now on");
            return;
        }
        self.on = on;
        log(if on {
            "pause: in a game: the game's pause (the menu among it) no longer stops the world (pause_block)"
        } else {
            "pause: out of a game: the game pauses as it does on its own again"
        });
    }

    fn watch_block(&mut self, now: u64, log: &mut dyn FnMut(&str)) {
        if self.state != 1 || !self.on {
            return;
        }
        let Some(kind1) = read_u32(self.requests) else {
            return;
        };
        if kind1 != 0 && !self.asking {
            self.asking = true;
            self.asked_at = now;
            self.asks += 1;
            log(&format!(
                "pause: the game asked to pause ({kind1} request(s); {} time(s) so far): not let in, the world goes on",
                self.asks
            ));
        } else if kind1 == 0 && self.asking {
            self.asking = false;
            log(&format!(
                "pause: the game's pause request ended after {} ms",
                now.saturating_sub(self.asked_at)
            ));
        }
    }

    fn menu_up(&self) -> bool {
        self.state == 1 && self.on && self.asking
    }

    fn menu_state(&self) -> Option<bool> {
        (self.state == 1 && self.on).then_some(self.asking)
    }
}

#[derive(Debug, Default)]
pub struct Keeper {
    watch: Watch,
    thread: i32,
    keep_broken: bool,
    unpause_broken: bool,
    timer_broken: bool,
    checked: bool,
    hold_until: u64,
    calls: i32,
    stuck_said: bool,
    pauses: i32,
    slept: i32,
    block: Block,
}

fn invoke_native(
    invoker: &Mutex<Invoker>,
    id: u64,
    args: &[u64],
) -> Option<[u64; NATIVE_RET_CELLS]> {
    let mut invoker = invoker.lock().ok()?;
    if !invoker.native_exists(id) {
        return None;
    }
    let ret = invoker.invoke(id, args);
    if invoker.last_fault() != 0 {
        return None;
    }
    Some(ret)
}

fn native_exists(invoker: &Mutex<Invoker>, id: u64) -> bool {
    invoker.lock().ok().is_some_and(|inv| inv.native_exists(id))
}

impl Keeper {
    pub fn menu_state(&self) -> Option<bool> {
        self.block.menu_state()
    }

    pub fn menu_up(&self) -> bool {
        self.block.menu_up()
    }

    #[cfg(test)]
    pub(crate) fn force_block_for_test(&mut self, on: bool, asking: bool) {
        self.block.state = 1;
        self.block.on = on;
        self.block.asking = asking;
    }

    fn keep_running(
        &mut self,
        invoker: &Mutex<Invoker>,
        cfg: &RuntimeConfig,
        log: &mut dyn FnMut(&str),
    ) {
        if self.keep_broken {
            return;
        }
        if !self.checked {
            self.checked = true;
            if !native_exists(invoker, SET_THIS_SCRIPT_CAN_BE_PAUSED)
                || !native_exists(invoker, GET_ID_OF_THIS_THREAD)
            {
                self.keep_broken = true;
                log("pause: SET_THIS_SCRIPT_CAN_BE_PAUSED or GET_ID_OF_THIS_THREAD is not in this game: our pass stops with the game's pause");
                return;
            }
        }
        let Some(ret) = invoke_native(invoker, GET_ID_OF_THIS_THREAD, &[]) else {
            return;
        };
        let th = ret[0] as u32 as i32;
        if th <= 0 {
            return;
        }
        if cfg.pause_keep_running && th != self.thread {
            if invoke_native(invoker, SET_THIS_SCRIPT_CAN_BE_PAUSED, &[0]).is_none() {
                self.keep_broken = true;
                log("pause: SET_THIS_SCRIPT_CAN_BE_PAUSED faulted (guarded): not called again; our pass stops with the game's pause");
                return;
            }
            let moved = if self.thread != 0 {
                " (moved from another thread)"
            } else {
                ""
            };
            log(&format!(
                "pause: game script thread {th} (the one our pass runs in) set not to pause with the game{moved}"
            ));
            self.thread = th;
        } else if !cfg.pause_keep_running && self.thread != 0 && th == self.thread {
            let _ = invoke_native(invoker, SET_THIS_SCRIPT_CAN_BE_PAUSED, &[1]);
            log(&format!(
                "pause: pause_keep_running=0: game script thread {th} pauses with the game again"
            ));
            self.thread = 0;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        invoker: &Mutex<Invoker>,
        cfg: &RuntimeConfig,
        my_id: i32,
        ped_valid: bool,
        loadscreen: bool,
        game_base: usize,
        game_build: u32,
        now: u64,
        log: &mut dyn FnMut(&str),
    ) {
        self.keep_running(invoker, cfg, log);
        if cfg.pause_block && self.block.state == 0 {
            self.block.prepare_image(game_base, game_build, log);
        }
        {
            let in_game = my_id >= 0 && ped_valid && !loadscreen;
            self.block.set_block(cfg.pause_block && in_game, log);
            self.block.watch_block(now, log);
        }
        if self.timer_broken {
            return;
        }
        let Some(ret) = invoke_native(invoker, GET_GAME_TIMER, &[]) else {
            self.timer_broken = true;
            log("pause: GET_GAME_TIMER faulted (guarded): the pause is not watched");
            return;
        };
        let game = i64::from(ret[0] as u32 as i32);
        match self.watch.feed(now, game) {
            WatchEvent::Stopped => {
                self.pauses += 1;
                self.calls = 0;
                self.stuck_said = false;
                let mode = if !cfg.pause_world_runs {
                    "the world stays paused (pause_world_runs=0)"
                } else if self.unpause_broken {
                    "SET_GAME_PAUSED does not work here: the world stays paused"
                } else {
                    "SET_GAME_PAUSED(FALSE) to keep the world going"
                };
                log(&format!(
                    "pause: the game's clock stopped {} ms ago (paused, {} so far) and our pass still runs; {mode}",
                    now.saturating_sub(self.watch.paused_at),
                    self.pauses
                ));
            }
            WatchEvent::Going => {
                log(&format!(
                    "pause: the game's clock going again after {} ms ({} calls of SET_GAME_PAUSED(FALSE))",
                    now.saturating_sub(self.watch.paused_at),
                    self.calls
                ));
            }
            WatchEvent::Slept => {
                self.slept += 1;
                log(&format!(
                    "pause: our pass did not run for {} ms and the game's clock moved {} ms: the game paused us with it ({} so far; pause_keep_running {}, thread set {})",
                    self.watch.gap_ms,
                    self.watch.game_ms,
                    self.slept,
                    i32::from(cfg.pause_keep_running),
                    self.thread
                ));
            }
            WatchEvent::None => {}
        }
        if self.watch.paused {
            self.hold_until = now.saturating_add(1000);
        }
        let in_game = my_id >= 0 && ped_valid && !loadscreen;
        if !cfg.pause_world_runs || self.unpause_broken || !in_game || now >= self.hold_until {
            return;
        }
        if !native_exists(invoker, SET_GAME_PAUSED) {
            self.unpause_broken = true;
            log("pause: SET_GAME_PAUSED is not in this game: the world stays paused under the menu");
            return;
        }
        if invoke_native(invoker, SET_GAME_PAUSED, &[0]).is_none() {
            self.unpause_broken = true;
            log("pause: SET_GAME_PAUSED faulted (guarded): not called again; the world stays paused under the menu");
            return;
        }
        self.calls += 1;
        if self.watch.paused && !self.stuck_said && now.saturating_sub(self.watch.paused_at) > 3000 {
            self.stuck_said = true;
            log(&format!(
                "pause: {} calls of SET_GAME_PAUSED(FALSE) and the game's clock still stands after 3 s: it does not unpause this game (pause_world_runs=0 stops trying)",
                self.calls
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::natives::NativeContext;
    use std::cell::{Cell, RefCell};

    thread_local! {
        static T_THREAD: Cell<i32> = const { Cell::new(0) };
        static T_GAME: Cell<i32> = const { Cell::new(0) };
        static T_GAME_CALLS: Cell<usize> = const { Cell::new(0) };
        static T_KEEP_ARGS: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
        static T_UNPAUSE_ARGS: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
        static T_KEEP_FAULT: Cell<bool> = const { Cell::new(false) };
        static T_UNPAUSE_FAULT: Cell<bool> = const { Cell::new(false) };
        static T_TIMER_FAULT: Cell<bool> = const { Cell::new(false) };
    }

    struct Logs(RefCell<Vec<String>>);

    impl Logs {
        fn new() -> Self {
            Logs(RefCell::new(Vec::new()))
        }

        fn push(&self, line: &str) {
            self.0.borrow_mut().push(line.to_string());
        }

        fn len(&self) -> usize {
            self.0.borrow().len()
        }

        fn get(&self, index: usize) -> String {
            self.0.borrow().get(index).cloned().unwrap_or_default()
        }

        fn any(&self, needle: &str) -> bool {
            self.0.borrow().iter().any(|line| line.contains(needle))
        }

        fn count(&self, needle: &str) -> usize {
            self.0
                .borrow()
                .iter()
                .filter(|line| line.contains(needle))
                .count()
        }
    }

    fn reset_test_state() {
        T_THREAD.with(|v| v.set(0));
        T_GAME.with(|v| v.set(0));
        T_GAME_CALLS.with(|v| v.set(0));
        T_KEEP_ARGS.with(|v| v.borrow_mut().clear());
        T_UNPAUSE_ARGS.with(|v| v.borrow_mut().clear());
        T_KEEP_FAULT.with(|v| v.set(false));
        T_UNPAUSE_FAULT.with(|v| v.set(false));
        T_TIMER_FAULT.with(|v| v.set(false));
    }

    fn keep_args() -> Vec<i32> {
        T_KEEP_ARGS.with(|v| v.borrow().clone())
    }

    fn unpause_args() -> Vec<i32> {
        T_UNPAUSE_ARGS.with(|v| v.borrow().clone())
    }

    fn timer_calls() -> usize {
        T_GAME_CALLS.with(|v| v.get())
    }

    fn args(ctx: &NativeContext) -> &[u64] {
        unsafe { std::slice::from_raw_parts(ctx.args, ctx.argc as usize) }
    }

    unsafe extern "system" fn h_thread(ctx: *mut NativeContext) {
        let value = T_THREAD.with(|v| v.get());
        *(*ctx).ret = value as u32 as u64;
    }

    unsafe extern "system" fn h_keep(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        let values = args(ctx);
        let value = values.first().copied().unwrap_or(0) as u32 as i32;
        T_KEEP_ARGS.with(|v| v.borrow_mut().push(value));
        if T_KEEP_FAULT.with(|v| v.get()) {
            let _ = std::ptr::read_volatile(std::ptr::null::<u64>());
        }
    }

    unsafe extern "system" fn h_unpause(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        let values = args(ctx);
        let value = values.first().copied().unwrap_or(0) as u32 as i32;
        T_UNPAUSE_ARGS.with(|v| v.borrow_mut().push(value));
        if T_UNPAUSE_FAULT.with(|v| v.get()) {
            let _ = std::ptr::read_volatile(std::ptr::null::<u64>());
        }
    }

    unsafe extern "system" fn h_timer(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        T_GAME_CALLS.with(|v| v.set(v.get() + 1));
        if T_TIMER_FAULT.with(|v| v.get()) {
            let _ = std::ptr::read_volatile(std::ptr::null::<u64>());
        }
        let game = T_GAME.with(|v| v.get());
        *ctx.ret = game as u32 as u64;
    }

    fn run_step(
        keeper: &mut Keeper,
        invoker: &Mutex<Invoker>,
        cfg: &RuntimeConfig,
        my_id: i32,
        ped_valid: bool,
        loadscreen: bool,
        now: u64,
        logs: &Logs,
    ) {
        let mut log = |line: &str| logs.push(line);
        keeper.step(
            invoker, cfg, my_id, ped_valid, loadscreen, 0, KNOWN_BUILD, now, &mut log,
        );
    }

    #[test]
    fn watch_reports_stopped_going_and_slept_like_pausecalc() {
        let mut watch = Watch::default();
        assert_eq!(watch.feed(1000, 100), WatchEvent::None);
        assert_eq!(watch.feed(1100, 180), WatchEvent::None);
        assert_eq!(watch.feed(1200, 180), WatchEvent::None);
        assert_eq!(watch.feed(1300, 180), WatchEvent::None);
        assert_eq!(watch.feed(1400, 180), WatchEvent::Stopped);
        assert!(watch.paused);
        assert_eq!(watch.paused_at, 1100);
        assert_eq!(watch.feed(1500, 180), WatchEvent::None);
        assert_eq!(watch.feed(1600, 185), WatchEvent::None);
        assert_eq!(watch.feed(1700, 220), WatchEvent::Going);
        assert!(!watch.paused);
        assert_eq!(watch.paused_at, 1100);

        let mut slept = Watch::default();
        assert_eq!(slept.feed(1000, 100), WatchEvent::None);
        assert_eq!(slept.feed(1100, 200), WatchEvent::None);
        assert_eq!(slept.feed(2500, 205), WatchEvent::Slept);
        assert_eq!(slept.gap_ms, 1400);
        assert_eq!(slept.game_ms, 5);
        assert!(!slept.paused);

        let mut awake = Watch::default();
        assert_eq!(awake.feed(0, 0), WatchEvent::None);
        assert_eq!(awake.feed(500, 500), WatchEvent::None);
        assert_eq!(awake.feed(1600, 900), WatchEvent::None);
        assert!(!awake.paused);
    }

    #[test]
    fn sleep_clears_a_pause_when_the_clock_moved_too_little() {
        let mut watch = Watch::default();
        assert_eq!(watch.feed(1000, 100), WatchEvent::None);
        assert_eq!(watch.feed(1100, 100), WatchEvent::None);
        assert_eq!(watch.feed(1400, 100), WatchEvent::Stopped);
        assert_eq!(watch.feed(2500, 100), WatchEvent::Slept);
        assert!(!watch.paused);
        assert_eq!(watch.gap_ms, 1100);
        assert_eq!(watch.game_ms, 0);
    }

    #[test]
    fn keep_running_marks_threads_once_and_releases_when_disabled() {
        reset_test_state();
        let invoker = Mutex::new(Invoker::new(None));
        {
            let mut reg = invoker.lock().unwrap();
            reg.register(GET_ID_OF_THIS_THREAD, h_thread);
            reg.register(SET_THIS_SCRIPT_CAN_BE_PAUSED, h_keep);
        }
        let mut keeper = Keeper::default();
        let logs = Logs::new();
        let mut log = |line: &str| logs.push(line);
        let mut cfg = RuntimeConfig::new("Ana");
        T_THREAD.with(|v| v.set(42));
        keeper.keep_running(&invoker, &cfg, &mut log);
        assert_eq!(keeper.thread, 42);
        assert_eq!(keep_args(), vec![0]);
        assert!(logs.get(0).contains("thread 42"));
        keeper.keep_running(&invoker, &cfg, &mut log);
        assert_eq!(keep_args().len(), 1);
        T_THREAD.with(|v| v.set(43));
        keeper.keep_running(&invoker, &cfg, &mut log);
        assert_eq!(keeper.thread, 43);
        assert_eq!(keep_args(), vec![0, 0]);
        assert!(logs.get(1).contains("moved from another thread"));
        cfg.pause_keep_running = false;
        keeper.keep_running(&invoker, &cfg, &mut log);
        assert_eq!(keeper.thread, 0);
        assert_eq!(keep_args(), vec![0, 0, 1]);
        assert!(logs.get(2).contains("pause_keep_running=0"));
        keeper.keep_running(&invoker, &cfg, &mut log);
        assert_eq!(keep_args().len(), 3);
    }

    #[test]
    fn missing_keep_running_natives_mark_broken_once() {
        reset_test_state();
        let invoker = Mutex::new(Invoker::new(None));
        let mut keeper = Keeper::default();
        let logs = Logs::new();
        let mut log = |line: &str| logs.push(line);
        let cfg = RuntimeConfig::new("Ana");
        keeper.keep_running(&invoker, &cfg, &mut log);
        assert!(keeper.keep_broken);
        assert_eq!(logs.len(), 1);
        keeper.keep_running(&invoker, &cfg, &mut log);
        assert_eq!(logs.len(), 1);

        let invoker = Mutex::new(Invoker::new(None));
        invoker
            .lock()
            .unwrap()
            .register(GET_ID_OF_THIS_THREAD, h_thread);
        let mut keeper = Keeper::default();
        let logs = Logs::new();
        let mut log = |line: &str| logs.push(line);
        keeper.keep_running(&invoker, &cfg, &mut log);
        assert!(keeper.keep_broken);
    }

    #[test]
    fn keep_running_zero_thread_is_ignored() {
        reset_test_state();
        let invoker = Mutex::new(Invoker::new(None));
        {
            let mut reg = invoker.lock().unwrap();
            reg.register(GET_ID_OF_THIS_THREAD, h_thread);
            reg.register(SET_THIS_SCRIPT_CAN_BE_PAUSED, h_keep);
        }
        let mut keeper = Keeper::default();
        let logs = Logs::new();
        let mut log = |line: &str| logs.push(line);
        let cfg = RuntimeConfig::new("Ana");
        keeper.keep_running(&invoker, &cfg, &mut log);
        assert_eq!(keeper.thread, 0);
        assert!(keep_args().is_empty());
        assert!(logs.len() == 0);
    }

    #[cfg(windows)]
    #[test]
    fn keep_running_fault_marks_broken_without_repeating() {
        reset_test_state();
        T_THREAD.with(|v| v.set(7));
        T_KEEP_FAULT.with(|v| v.set(true));
        let invoker = Mutex::new(Invoker::new(None));
        {
            let mut reg = invoker.lock().unwrap();
            reg.register(GET_ID_OF_THIS_THREAD, h_thread);
            reg.register(SET_THIS_SCRIPT_CAN_BE_PAUSED, h_keep);
        }
        let mut keeper = Keeper::default();
        let logs = Logs::new();
        let mut log = |line: &str| logs.push(line);
        let cfg = RuntimeConfig::new("Ana");
        keeper.keep_running(&invoker, &cfg, &mut log);
        assert!(keeper.keep_broken);
        assert_eq!(keeper.thread, 0);
        assert_eq!(keep_args().len(), 1);
        assert!(logs.get(0).contains("SET_THIS_SCRIPT_CAN_BE_PAUSED faulted"));
        keeper.keep_running(&invoker, &cfg, &mut log);
        assert_eq!(keep_args().len(), 1);
    }

    #[test]
    fn world_runs_calls_unpause_while_the_clock_stands_and_stops_after_hold() {
        reset_test_state();
        let invoker = Mutex::new(Invoker::new(None));
        {
            let mut reg = invoker.lock().unwrap();
            reg.register(GET_ID_OF_THIS_THREAD, h_thread);
            reg.register(SET_THIS_SCRIPT_CAN_BE_PAUSED, h_keep);
            reg.register(GET_GAME_TIMER, h_timer);
            reg.register(SET_GAME_PAUSED, h_unpause);
        }
        T_THREAD.with(|v| v.set(10));
        T_GAME.with(|v| v.set(1000));
        let mut cfg = RuntimeConfig::new("Ana");
        cfg.pause_block = false;
        let mut keeper = Keeper::default();
        let logs = Logs::new();

        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1000, &logs);
        assert!(unpause_args().is_empty());
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1100, &logs);
        assert!(unpause_args().is_empty());
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1300, &logs);
        assert_eq!(unpause_args(), vec![0]);
        assert_eq!(keeper.pauses, 1);
        assert_eq!(keeper.calls, 1);
        assert!(logs.any("the game's clock stopped"));
        assert!(logs.any("SET_GAME_PAUSED(FALSE) to keep the world going"));

        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1400, &logs);
        assert_eq!(unpause_args().len(), 2);
        assert_eq!(keeper.calls, 2);

        T_GAME.with(|v| v.set(1200));
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1500, &logs);
        assert_eq!(keeper.calls, 3);
        assert!(logs.any(
            "the game's clock going again after 500 ms (2 calls of SET_GAME_PAUSED(FALSE))"
        ));
        assert_eq!(unpause_args().len(), 3);

        T_GAME.with(|v| v.set(1300));
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 2400, &logs);
        assert_eq!(unpause_args().len(), 3);
    }

    #[test]
    fn world_runs_can_be_disabled_and_requires_in_game() {
        reset_test_state();
        let invoker = Mutex::new(Invoker::new(None));
        {
            let mut reg = invoker.lock().unwrap();
            reg.register(GET_ID_OF_THIS_THREAD, h_thread);
            reg.register(SET_THIS_SCRIPT_CAN_BE_PAUSED, h_keep);
            reg.register(GET_GAME_TIMER, h_timer);
            reg.register(SET_GAME_PAUSED, h_unpause);
        }
        T_THREAD.with(|v| v.set(10));
        T_GAME.with(|v| v.set(1000));
        let mut cfg = RuntimeConfig::new("Ana");
        cfg.pause_block = false;
        cfg.pause_world_runs = false;
        let mut keeper = Keeper::default();
        let logs = Logs::new();
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1000, &logs);
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1100, &logs);
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1300, &logs);
        assert!(unpause_args().is_empty());
        assert!(logs.any("the world stays paused (pause_world_runs=0)"));

        let mut cfg = RuntimeConfig::new("Ana");
        cfg.pause_block = false;
        for (id, ped, loading) in [(-1, true, false), (5, false, false), (5, true, true)] {
            let mut keeper = Keeper::default();
            let logs = Logs::new();
            run_step(&mut keeper, &invoker, &cfg, id, ped, loading, 1000, &logs);
            run_step(&mut keeper, &invoker, &cfg, id, ped, loading, 1100, &logs);
            run_step(&mut keeper, &invoker, &cfg, id, ped, loading, 1300, &logs);
        }
        assert!(unpause_args().is_empty());
    }

    #[test]
    fn missing_unpause_and_timer_faults_mark_broken_once() {
        reset_test_state();
        T_THREAD.with(|v| v.set(10));
        T_GAME.with(|v| v.set(1000));
        let invoker = Mutex::new(Invoker::new(None));
        {
            let mut reg = invoker.lock().unwrap();
            reg.register(GET_ID_OF_THIS_THREAD, h_thread);
            reg.register(SET_THIS_SCRIPT_CAN_BE_PAUSED, h_keep);
            reg.register(GET_GAME_TIMER, h_timer);
        }
        let mut cfg = RuntimeConfig::new("Ana");
        cfg.pause_block = false;
        let mut keeper = Keeper::default();
        let logs = Logs::new();
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1000, &logs);
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1100, &logs);
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1300, &logs);
        assert!(keeper.unpause_broken);
        assert!(logs.any("SET_GAME_PAUSED is not in this game"));
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1400, &logs);
        assert_eq!(logs.count("SET_GAME_PAUSED is not in this game"), 1);

        let invoker = Mutex::new(Invoker::new(None));
        let mut keeper = Keeper::default();
        let logs = Logs::new();
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1000, &logs);
        assert!(keeper.timer_broken);
        assert!(logs.any(
            "GET_GAME_TIMER faulted (guarded): the pause is not watched"
        ));
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 2000, &logs);
        assert_eq!(
            logs.count("GET_GAME_TIMER faulted (guarded): the pause is not watched"),
            1
        );
    }

    #[cfg(windows)]
    #[test]
    fn faulting_unpause_marks_broken_and_faulting_timer_marks_broken() {
        reset_test_state();
        T_THREAD.with(|v| v.set(10));
        T_GAME.with(|v| v.set(1000));
        T_UNPAUSE_FAULT.with(|v| v.set(true));
        let invoker = Mutex::new(Invoker::new(None));
        {
            let mut reg = invoker.lock().unwrap();
            reg.register(GET_ID_OF_THIS_THREAD, h_thread);
            reg.register(SET_THIS_SCRIPT_CAN_BE_PAUSED, h_keep);
            reg.register(GET_GAME_TIMER, h_timer);
            reg.register(SET_GAME_PAUSED, h_unpause);
        }
        let mut cfg = RuntimeConfig::new("Ana");
        cfg.pause_block = false;
        let mut keeper = Keeper::default();
        let logs = Logs::new();
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1000, &logs);
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1100, &logs);
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1300, &logs);
        assert!(keeper.unpause_broken);
        assert_eq!(unpause_args().len(), 1);
        assert!(logs.any("SET_GAME_PAUSED faulted (guarded)"));
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1400, &logs);
        assert_eq!(unpause_args().len(), 1);

        T_TIMER_FAULT.with(|v| v.set(true));
        T_GAME_CALLS.with(|v| v.set(0));
        let mut keeper = Keeper::default();
        let logs = Logs::new();
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1000, &logs);
        assert!(keeper.timer_broken);
        run_step(&mut keeper, &invoker, &cfg, 5, true, false, 1100, &logs);
        assert_eq!(timer_calls(), 1);
    }

    #[cfg(windows)]
    #[test]
    fn block_patch_prepares_masks_requests_and_restores() {
        let mut bits = Box::new(BITS_WAS);
        let mut script = Box::new(SCRIPT_WAS);
        let requests = Box::new(std::sync::atomic::AtomicU32::new(0));
        let bits_ptr = bits.as_mut_ptr() as usize;
        let script_ptr = script.as_mut_ptr() as usize;
        let requests_ptr = requests.as_ptr() as usize;

        let mut keeper = Keeper::default();
        let logs = Logs::new();
        let mut log = |line: &str| logs.push(line);
        keeper
            .block
            .prepare_layout(bits_ptr, script_ptr, requests_ptr, KNOWN_BUILD, &mut log);
        assert_eq!(keeper.block.state, 1);
        assert_eq!(*bits, BITS_NEW);
        assert_eq!(*script, SCRIPT_WAS);
        assert!(logs.get(0).contains("pause_block: ready"));
        assert!(!keeper.menu_up());
        assert_eq!(keeper.menu_state(), None);

        keeper.block.set_block(true, &mut log);
        assert!(keeper.block.on);
        assert_eq!(bits[2], 0xFE);
        assert_eq!(script[0], 0xC3);
        assert!(logs.get(1).contains("no longer stops the world"));
        assert_eq!(keeper.menu_state(), Some(false));
        assert!(!keeper.menu_up());

        requests.store(2, std::sync::atomic::Ordering::SeqCst);
        keeper.block.watch_block(1000, &mut log);
        assert!(keeper.block.asking);
        assert_eq!(keeper.block.asks, 1);
        assert_eq!(keeper.block.asked_at, 1000);
        assert!(keeper.menu_up());
        assert_eq!(keeper.menu_state(), Some(true));
        assert!(logs.get(2).contains("2 request(s); 1 time(s) so far"));
        keeper.block.watch_block(1100, &mut log);
        assert_eq!(keeper.block.asks, 1);

        requests.store(0, std::sync::atomic::Ordering::SeqCst);
        keeper.block.watch_block(1250, &mut log);
        assert!(!keeper.block.asking);
        assert!(!keeper.menu_up());
        assert_eq!(keeper.menu_state(), Some(false));
        assert!(logs.get(3).contains("pause request ended after 250 ms"));
        keeper.block.watch_block(1300, &mut log);
        assert_eq!(logs.len(), 4);

        keeper.block.set_block(false, &mut log);
        assert!(!keeper.block.on);
        assert_eq!(bits[2], 0xFF);
        assert_eq!(script[0], 0xC6);
        assert_eq!(keeper.menu_state(), None);
        assert!(!keeper.menu_up());
        assert!(logs.get(4).contains("game pauses as it does on its own again"));
    }

    #[cfg(windows)]
    #[test]
    fn block_patch_accepts_already_patched_bytes_and_refuses_mismatches() {
        let mut bits = Box::new(BITS_NEW);
        let mut script = Box::new(SCRIPT_WAS);
        let requests = Box::new(std::sync::atomic::AtomicU32::new(0));
        let mut block = Block::default();
        let logs = Logs::new();
        let mut log = |line: &str| logs.push(line);
        block.prepare_layout(
            bits.as_mut_ptr() as usize,
            script.as_mut_ptr() as usize,
            requests.as_ptr() as usize,
            KNOWN_BUILD,
            &mut log,
        );
        assert_eq!(block.state, 1);
        assert_eq!(*bits, BITS_NEW);

        let mut wrong_build = Block::default();
        let logs = Logs::new();
        let mut log = |line: &str| logs.push(line);
        let mut untouched = Box::new(BITS_WAS);
        wrong_build.prepare_layout(
            untouched.as_mut_ptr() as usize,
            script.as_mut_ptr() as usize,
            requests.as_ptr() as usize,
            KNOWN_BUILD + 1,
            &mut log,
        );
        assert_eq!(wrong_build.state, -1);
        assert_eq!(*untouched, BITS_WAS);
        assert!(logs.get(0).contains("not game build 1.0.2.1"));
        wrong_build.set_block(true, &mut log);
        assert_eq!(*untouched, BITS_WAS);

        let mut bad_bits = Box::new([0u8; 10]);
        let logs = Logs::new();
        let mut log = |line: &str| logs.push(line);
        let mut block = Block::default();
        block.prepare_layout(
            bad_bits.as_mut_ptr() as usize,
            script.as_mut_ptr() as usize,
            requests.as_ptr() as usize,
            KNOWN_BUILD,
            &mut log,
        );
        assert_eq!(block.state, -1);
        assert!(logs.get(0).contains("(pause bits)"));

        let mut good_bits = Box::new(BITS_WAS);
        let mut bad_script = Box::new([0u8; 15]);
        let logs = Logs::new();
        let mut log = |line: &str| logs.push(line);
        let mut block = Block::default();
        block.prepare_layout(
            good_bits.as_mut_ptr() as usize,
            bad_script.as_mut_ptr() as usize,
            requests.as_ptr() as usize,
            KNOWN_BUILD,
            &mut log,
        );
        assert_eq!(block.state, -1);
        assert!(logs.get(0).contains("(script pause)"));
        assert_eq!(*good_bits, BITS_WAS);

        let logs = Logs::new();
        let mut log = |line: &str| logs.push(line);
        let mut block = Block::default();
        block.prepare_image(0, KNOWN_BUILD, &mut log);
        assert_eq!(block.state, -1);
        assert!(logs.get(0).contains("no game image"));
    }

    #[cfg(windows)]
    #[test]
    fn step_drives_block_from_in_game_and_reads_requests_for_menu_state() {
        reset_test_state();
        let mut bits = Box::new(BITS_WAS);
        let mut script = Box::new(SCRIPT_WAS);
        let requests = Box::new(std::sync::atomic::AtomicU32::new(0));
        let invoker = Mutex::new(Invoker::new(None));
        {
            let mut reg = invoker.lock().unwrap();
            reg.register(GET_ID_OF_THIS_THREAD, h_thread);
            reg.register(SET_THIS_SCRIPT_CAN_BE_PAUSED, h_keep);
            reg.register(GET_GAME_TIMER, h_timer);
            reg.register(SET_GAME_PAUSED, h_unpause);
        }
        T_THREAD.with(|v| v.set(9));
        T_GAME.with(|v| v.set(500));
        let mut cfg = RuntimeConfig::new("Ana");
        cfg.pause_world_runs = false;
        let mut keeper = Keeper::default();
        let logs = Logs::new();
        let mut log = |line: &str| logs.push(line);
        keeper.block.prepare_layout(
            bits.as_mut_ptr() as usize,
            script.as_mut_ptr() as usize,
            requests.as_ptr() as usize,
            KNOWN_BUILD,
            &mut log,
        );
        let mut step_log = |line: &str| logs.push(line);
        keeper.step(
            &invoker, &cfg, 5, true, false, 0, KNOWN_BUILD, 1000, &mut step_log,
        );
        assert!(keeper.block.on);
        assert_eq!(bits[2], 0xFE);
        assert_eq!(script[0], 0xC3);
        assert_eq!(keeper.menu_state(), Some(false));

        requests.store(3, std::sync::atomic::Ordering::SeqCst);
        let mut step_log = |line: &str| logs.push(line);
        keeper.step(
            &invoker, &cfg, 5, true, false, 0, KNOWN_BUILD, 1100, &mut step_log,
        );
        assert_eq!(keeper.menu_state(), Some(true));
        assert!(keeper.menu_up());

        T_GAME.with(|v| v.set(600));
        let mut step_log = |line: &str| logs.push(line);
        keeper.step(
            &invoker, &cfg, 5, false, false, 0, KNOWN_BUILD, 1200, &mut step_log,
        );
        assert!(!keeper.block.on);
        assert_eq!(bits[2], 0xFF);
        assert_eq!(script[0], 0xC6);
        assert_eq!(keeper.menu_state(), None);
        assert!(!keeper.menu_up());

        requests.store(0, std::sync::atomic::Ordering::SeqCst);
        T_GAME.with(|v| v.set(700));
        let mut step_log = |line: &str| logs.push(line);
        keeper.step(
            &invoker, &cfg, 5, true, true, 0, KNOWN_BUILD, 1300, &mut step_log,
        );
        assert!(!keeper.block.on);
    }
}
