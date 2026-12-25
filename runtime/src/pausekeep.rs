use crate::pausecalc::{Event, Watch};

pub const K_BUILD: u32 = 1_794_606_036;
pub const K_CAN_BE_PAUSED: u64 = 0x8609_15E7_CDEA_C891;
pub const K_SET_GAME_PAUSED: u64 = 0xD74E_21B5_0513_F772;
pub const K_THIS_THREAD: u64 = 0x9410_969F_AAAD_A3CB;
pub const K_GAME_TIMER: u64 = 0x582C_0998_B098_1713;
pub const K_PAUSE_BITS: u32 = 0x0222_6990;
pub const K_SCRIPT_PAUSE: u32 = 0x0222_6A50;
pub const K_REQUESTS: u32 = 0x0744_62F0;
pub const K_BITS_WAS: [u8; 10] = [0x08, 0x0D, 0xE2, 0xF8, 0x21, 0x05, 0xC3, 0xCC, 0xCC, 0xCC];
pub const K_BITS_NEW: [u8; 10] = [0x80, 0xE1, 0xFF, 0x08, 0x0D, 0xDF, 0xF8, 0x21, 0x05, 0xC3];
pub const K_SCRIPT_WAS: [u8; 15] = [
    0xC6, 0x05, 0x23, 0xF8, 0x21, 0x05, 0x01, 0xC6, 0x05, 0x1D, 0xF8, 0x21, 0x05, 0x00, 0xC3,
];

pub trait Host {
    fn game_version(&mut self) -> u32;
    fn game_base(&mut self) -> u64;
    fn read_memory(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn write_code(&mut self, addr: u64, bytes: &[u8]) -> bool;
    fn read_request(&mut self, addr: u64) -> Option<u32>;
    fn log(&mut self, line: &str);
    fn native_exists(&mut self, hash: u64) -> bool;
    fn call_bool(&mut self, hash: u64, arg: bool) -> bool;
    fn call_int(&mut self, hash: u64) -> Option<i32>;
    fn loading_screen(&mut self) -> bool;
}

pub struct Block {
    pub state: i32,
    pub on: bool,
    pub base: u64,
    pub asks: u32,
    pub asking: bool,
    pub asked_at: u64,
}

impl Default for Block {
    fn default() -> Self {
        Block {
            state: 0,
            on: false,
            base: 0,
            asks: 0,
            asking: false,
            asked_at: 0,
        }
    }
}

pub struct State {
    pub watch: Watch,
    pub thread: i32,
    pub keep_broken: bool,
    pub unpause_broken: bool,
    pub timer_broken: bool,
    pub checked: bool,
    pub hold_until: u64,
    pub calls: i32,
    pub stuck_said: bool,
    pub pauses: i32,
    pub slept: i32,
}

impl Default for State {
    fn default() -> Self {
        State {
            watch: Watch::default(),
            thread: 0,
            keep_broken: false,
            unpause_broken: false,
            timer_broken: false,
            checked: false,
            hold_until: 0,
            calls: 0,
            stuck_said: false,
            pauses: 0,
            slept: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cfg {
    pub pause_keep_running: bool,
    pub pause_world_runs: bool,
    pub pause_block: bool,
}

impl Default for Cfg {
    fn default() -> Self {
        Cfg {
            pause_keep_running: true,
            pause_world_runs: true,
            pause_block: true,
        }
    }
}

pub struct PauseKeep {
    pub state: State,
    pub block: Block,
    pub cfg: Cfg,
}

fn same_bytes<H: Host + ?Sized>(host: &mut H, addr: u64, want: &[u8]) -> bool {
    let mut have = vec![0u8; want.len()];
    host.read_memory(addr, &mut have) && have == want
}

impl PauseKeep {
    pub fn new() -> Self {
        PauseKeep {
            state: State::default(),
            block: Block::default(),
            cfg: Cfg::default(),
        }
    }

    pub fn menu_up(&self) -> bool {
        self.block.state == 1 && self.block.on && self.block.asking
    }

    fn prepare_block<H: Host + ?Sized>(&mut self, host: &mut H) {
        self.block.state = -1;
        if host.game_version() != K_BUILD {
            host.log("pause: pause_block: not game build 1.0.2.1: the game's pause is left as it is");
            return;
        }
        let base = host.game_base();
        self.block.base = base;
        if base == 0 {
            host.log("pause: pause_block: no game image: the game's pause is left as it is");
            return;
        }
        let bits_at = base.wrapping_add(u64::from(K_PAUSE_BITS));
        let script_at = base.wrapping_add(u64::from(K_SCRIPT_PAUSE));
        let bits = same_bytes(host, bits_at, &K_BITS_WAS)
            || same_bytes(host, bits_at, &K_BITS_NEW[..2]);
        if !bits || !same_bytes(host, script_at, &K_SCRIPT_WAS) {
            host.log(&format!(
                "pause: pause_block: the game's pause code is not as expected ({}): left as it is",
                if bits { "script pause" } else { "pause bits" }
            ));
            return;
        }
        if !same_bytes(host, bits_at, &K_BITS_NEW[..2])
            && !host.write_code(bits_at, &K_BITS_NEW)
        {
            host.log("pause: pause_block: could not write the game's pause code: left as it is");
            return;
        }
        self.block.state = 1;
        host.log(&format!(
            "pause: pause_block: ready (the game's pause requests at game+0x{:X}, its script pause at game+0x{:X})",
            K_PAUSE_BITS, K_SCRIPT_PAUSE
        ));
    }

    fn set_block<H: Host + ?Sized>(&mut self, host: &mut H, on: bool) {
        if self.block.state != 1 || on == self.block.on {
            return;
        }
        let mask: u8 = if on { 0xFE } else { 0xFF };
        let first: u8 = if on { 0xC3 } else { 0xC6 };
        let mask_at = self
            .block
            .base
            .wrapping_add(u64::from(K_PAUSE_BITS))
            .wrapping_add(2);
        let first_at = self.block.base.wrapping_add(u64::from(K_SCRIPT_PAUSE));
        if !host.write_code(mask_at, &[mask]) || !host.write_code(first_at, &[first]) {
            self.block.state = -1;
            host.log("pause: pause_block: could not write the game's pause code: left as it is from now on");
            return;
        }
        self.block.on = on;
        host.log(if on {
            "pause: in a game: the game's pause (the menu among it) no longer stops the world (pause_block)"
        } else {
            "pause: out of a game: the game pauses as it does on its own again"
        });
    }

    fn watch_block<H: Host + ?Sized>(&mut self, host: &mut H, now: u64) {
        if self.block.state != 1 || !self.block.on {
            return;
        }
        let at = self.block.base.wrapping_add(u64::from(K_REQUESTS));
        let Some(kind1) = host.read_request(at) else {
            return;
        };
        if kind1 != 0 && !self.block.asking {
            self.block.asking = true;
            self.block.asked_at = now;
            self.block.asks += 1;
            host.log(&format!(
                "pause: the game asked to pause ({} request(s); {} time(s) so far): not let in, the world goes on",
                kind1, self.block.asks
            ));
        } else if kind1 == 0 && self.block.asking {
            self.block.asking = false;
            host.log(&format!(
                "pause: the game's pause request ended after {} ms",
                now.wrapping_sub(self.block.asked_at)
            ));
        }
    }
}

impl PauseKeep {
    fn keep_running<H: Host + ?Sized>(&mut self, host: &mut H) {
        if self.state.keep_broken {
            return;
        }
        if !self.state.checked {
            self.state.checked = true;
            if !host.native_exists(K_CAN_BE_PAUSED) || !host.native_exists(K_THIS_THREAD) {
                self.state.keep_broken = true;
                host.log(
                    "pause: SET_THIS_SCRIPT_CAN_BE_PAUSED or GET_ID_OF_THIS_THREAD is not in this game: our pass stops with the game's pause",
                );
                return;
            }
        }
        let Some(th) = host.call_int(K_THIS_THREAD) else {
            return;
        };
        if th <= 0 {
            return;
        }
        if self.cfg.pause_keep_running && th != self.state.thread {
            if !host.call_bool(K_CAN_BE_PAUSED, false) {
                self.state.keep_broken = true;
                host.log(
                    "pause: SET_THIS_SCRIPT_CAN_BE_PAUSED faulted (guarded): not called again; our pass stops with the game's pause",
                );
                return;
            }
            host.log(&format!(
                "pause: game script thread {} (the one our pass runs in) set not to pause with the game{}",
                th,
                if self.state.thread != 0 {
                    " (ViceHook moved us from another one)"
                } else {
                    ""
                }
            ));
            self.state.thread = th;
        } else if !self.cfg.pause_keep_running
            && self.state.thread != 0
            && th == self.state.thread
        {
            let _ = host.call_bool(K_CAN_BE_PAUSED, true);
            host.log(&format!(
                "pause: pause_keep_running=0: game script thread {} pauses with the game again",
                th
            ));
            self.state.thread = 0;
        }
    }

    pub fn step<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        me_valid: bool,
        my_id: i32,
        now: u64,
    ) {
        self.keep_running(host);
        if self.cfg.pause_block && self.block.state == 0 {
            self.prepare_block(host);
        }
        {
            let in_game = my_id >= 0 && me_valid && !host.loading_screen();
            self.set_block(host, self.cfg.pause_block && in_game);
            self.watch_block(host, now);
        }
        if self.state.timer_broken {
            return;
        }
        let Some(game) = host.call_int(K_GAME_TIMER) else {
            self.state.timer_broken = true;
            host.log("pause: GET_GAME_TIMER faulted (guarded): the pause is not watched");
            return;
        };
        match self.state.watch.feed(now, i64::from(game)) {
            Event::Stopped => {
                self.state.pauses += 1;
                self.state.calls = 0;
                self.state.stuck_said = false;
                host.log(&format!(
                    "pause: the game's clock stopped {} ms ago (paused, {} so far) and our pass still runs; {}",
                    now.wrapping_sub(self.state.watch.paused_at),
                    self.state.pauses,
                    if !self.cfg.pause_world_runs {
                        "the world stays paused (pause_world_runs=0)"
                    } else if self.state.unpause_broken {
                        "SET_GAME_PAUSED does not work here: the world stays paused"
                    } else {
                        "SET_GAME_PAUSED(FALSE) to keep the world going"
                    }
                ));
            }
            Event::Going => {
                host.log(&format!(
                    "pause: the game's clock going again after {} ms ({} calls of SET_GAME_PAUSED(FALSE))",
                    now.wrapping_sub(self.state.watch.paused_at),
                    self.state.calls
                ));
            }
            Event::Slept => {
                self.state.slept += 1;
                host.log(&format!(
                    "pause: our pass did not run for {} ms and the game's clock moved {} ms: the game paused us with it ({} so far; pause_keep_running {}, thread set {})",
                    self.state.watch.gap_ms,
                    self.state.watch.game_ms,
                    self.state.slept,
                    if self.cfg.pause_keep_running { 1 } else { 0 },
                    self.state.thread
                ));
            }
            Event::None => {}
        }
        if self.state.watch.paused {
            self.state.hold_until = now.wrapping_add(1000);
        }
        let in_game = my_id >= 0 && me_valid && !host.loading_screen();
        if !self.cfg.pause_world_runs
            || self.state.unpause_broken
            || !in_game
            || now >= self.state.hold_until
        {
            return;
        }
        if !host.native_exists(K_SET_GAME_PAUSED) {
            self.state.unpause_broken = true;
            host.log("pause: SET_GAME_PAUSED is not in this game: the world stays paused under the menu");
            return;
        }
        if !host.call_bool(K_SET_GAME_PAUSED, false) {
            self.state.unpause_broken = true;
            host.log(
                "pause: SET_GAME_PAUSED faulted (guarded): not called again; the world stays paused under the menu",
            );
            return;
        }
        self.state.calls += 1;
        if self.state.watch.paused
            && !self.state.stuck_said
            && now.wrapping_sub(self.state.watch.paused_at) > 3000
        {
            self.state.stuck_said = true;
            host.log(&format!(
                "pause: {} calls of SET_GAME_PAUSED(FALSE) and the game's clock still stands after 3 s: it does not unpause this game (pause_world_runs=0 stops trying)",
                self.state.calls
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const BASE: u64 = 0x1000_0000;

    struct Mock {
        version: u32,
        base: u64,
        mem: BTreeMap<u64, u8>,
        bad_reads: Vec<(u64, u64)>,
        writes: Vec<(u64, Vec<u8>)>,
        write_fail: BTreeSet<u64>,
        request: u32,
        request_fault: bool,
        request_reads: usize,
        request_addr: u64,
        natives: BTreeSet<u64>,
        bool_calls: Vec<(u64, bool)>,
        bool_faults: BTreeSet<u64>,
        int_calls: Vec<u64>,
        ints: BTreeMap<u64, i32>,
        loading: bool,
        loading_calls: usize,
        version_calls: usize,
        base_calls: usize,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                version: K_BUILD,
                base: BASE,
                mem: BTreeMap::new(),
                bad_reads: Vec::new(),
                writes: Vec::new(),
                write_fail: BTreeSet::new(),
                request: 0,
                request_fault: false,
                request_reads: 0,
                request_addr: 0,
                natives: BTreeSet::new(),
                bool_calls: Vec::new(),
                bool_faults: BTreeSet::new(),
                int_calls: Vec::new(),
                ints: BTreeMap::new(),
                loading: false,
                loading_calls: 0,
                version_calls: 0,
                base_calls: 0,
                logs: Vec::new(),
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn block_read(&mut self, addr: u64, len: usize) {
            self.bad_reads.push((addr, addr.saturating_add(len as u64)));
        }

        fn blocked(&self, addr: u64, len: usize) -> bool {
            let end = addr.saturating_add(len as u64);
            self.bad_reads
                .iter()
                .any(|&(lo, hi)| addr < hi && end > lo)
        }
    }

    impl Host for Mock {
        fn game_version(&mut self) -> u32 {
            self.version_calls += 1;
            self.version
        }

        fn game_base(&mut self) -> u64 {
            self.base_calls += 1;
            self.base
        }

        fn read_memory(&mut self, addr: u64, out: &mut [u8]) -> bool {
            if self.blocked(addr, out.len()) {
                return false;
            }
            for (i, b) in out.iter_mut().enumerate() {
                *b = self
                    .mem
                    .get(&addr.wrapping_add(i as u64))
                    .copied()
                    .unwrap_or(0);
            }
            true
        }

        fn write_code(&mut self, addr: u64, bytes: &[u8]) -> bool {
            self.writes.push((addr, bytes.to_vec()));
            if self.write_fail.contains(&addr) {
                return false;
            }
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
            true
        }

        fn read_request(&mut self, addr: u64) -> Option<u32> {
            self.request_reads += 1;
            self.request_addr = addr;
            if self.request_fault {
                None
            } else {
                Some(self.request)
            }
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn native_exists(&mut self, hash: u64) -> bool {
            self.natives.contains(&hash)
        }

        fn call_bool(&mut self, hash: u64, arg: bool) -> bool {
            self.bool_calls.push((hash, arg));
            !self.bool_faults.contains(&hash)
        }

        fn call_int(&mut self, hash: u64) -> Option<i32> {
            self.int_calls.push(hash);
            self.ints.get(&hash).copied()
        }

        fn loading_screen(&mut self) -> bool {
            self.loading_calls += 1;
            self.loading
        }
    }

    fn bits_at() -> u64 {
        BASE + u64::from(K_PAUSE_BITS)
    }

    fn script_at() -> u64 {
        BASE + u64::from(K_SCRIPT_PAUSE)
    }

    fn ready() -> (Mock, PauseKeep) {
        let mut m = Mock::new();
        m.put(bits_at(), &K_BITS_WAS);
        m.put(script_at(), &K_SCRIPT_WAS);
        let mut pk = PauseKeep::new();
        pk.prepare_block(&mut m);
        m.logs.clear();
        m.writes.clear();
        (m, pk)
    }

    fn drive_stopped(m: &mut Mock, pk: &mut PauseKeep) -> u64 {
        m.ints.insert(K_GAME_TIMER, 5000);
        pk.set_block(m, true);
        m.logs.clear();
        m.writes.clear();
        pk.step(m, true, 7, 1000);
        let mut now = 1000u64;
        loop {
            now += 33;
            pk.step(m, true, 7, now);
            if pk.state.watch.paused {
                return now;
            }
        }
    }

    #[test]
    fn constants_match_client_tables() {
        assert_eq!(K_BUILD, 1_794_606_036);
        assert_eq!(K_CAN_BE_PAUSED, 0x8609_15E7_CDEA_C891);
        assert_eq!(K_SET_GAME_PAUSED, 0xD74E_21B5_0513_F772);
        assert_eq!(K_THIS_THREAD, 0x9410_969F_AAAD_A3CB);
        assert_eq!(K_GAME_TIMER, 0x582C_0998_B098_1713);
        assert_eq!(K_PAUSE_BITS, 0x222_6990);
        assert_eq!(K_SCRIPT_PAUSE, 0x222_6A50);
        assert_eq!(K_REQUESTS, 0x744_62F0);
        assert_eq!(
            K_BITS_WAS,
            [0x08, 0x0D, 0xE2, 0xF8, 0x21, 0x05, 0xC3, 0xCC, 0xCC, 0xCC]
        );
        assert_eq!(
            K_BITS_NEW,
            [0x80, 0xE1, 0xFF, 0x08, 0x0D, 0xDF, 0xF8, 0x21, 0x05, 0xC3]
        );
        assert_eq!(
            K_SCRIPT_WAS,
            [0xC6, 0x05, 0x23, 0xF8, 0x21, 0x05, 0x01, 0xC6, 0x05, 0x1D, 0xF8, 0x21, 0x05, 0x00, 0xC3]
        );
        let cfg = Cfg::default();
        assert!(cfg.pause_keep_running && cfg.pause_world_runs && cfg.pause_block);
        let pk = PauseKeep::new();
        assert_eq!(pk.block.state, 0);
        assert!(!pk.block.on && !pk.block.asking);
        assert_eq!(pk.block.asks, 0);
        assert_eq!(pk.state.thread, 0);
        assert!(!pk.state.checked && !pk.state.keep_broken && !pk.state.unpause_broken);
        assert!(!pk.state.timer_broken && !pk.state.stuck_said);
        assert_eq!(pk.state.calls, 0);
        assert_eq!(pk.state.pauses, 0);
        assert_eq!(pk.state.slept, 0);
        assert_eq!(pk.state.hold_until, 0);
        assert!(!pk.menu_up());
    }

    #[test]
    fn prepare_block_checks_version_image_and_code() {
        let mut m = Mock::new();
        m.version = K_BUILD - 1;
        let mut pk = PauseKeep::new();
        pk.prepare_block(&mut m);
        assert_eq!(pk.block.state, -1);
        assert_eq!(pk.block.base, 0);
        assert_eq!(m.version_calls, 1);
        assert_eq!(m.base_calls, 0);
        assert_eq!(
            m.logs,
            vec!["pause: pause_block: not game build 1.0.2.1: the game's pause is left as it is"]
        );

        let mut m = Mock::new();
        m.base = 0;
        let mut pk = PauseKeep::new();
        pk.prepare_block(&mut m);
        assert_eq!(pk.block.state, -1);
        assert_eq!(pk.block.base, 0);
        assert_eq!(m.base_calls, 1);
        assert_eq!(
            m.logs,
            vec!["pause: pause_block: no game image: the game's pause is left as it is"]
        );

        let mut m = Mock::new();
        m.put(bits_at(), &K_SCRIPT_WAS);
        m.put(script_at(), &K_SCRIPT_WAS);
        let mut pk = PauseKeep::new();
        pk.prepare_block(&mut m);
        assert_eq!(pk.block.state, -1);
        assert!(m.writes.is_empty());
        assert_eq!(
            m.logs,
            vec!["pause: pause_block: the game's pause code is not as expected (pause bits): left as it is"]
        );

        let mut m = Mock::new();
        m.put(bits_at(), &K_BITS_WAS);
        m.put(script_at(), &K_BITS_WAS);
        let mut pk = PauseKeep::new();
        pk.prepare_block(&mut m);
        assert_eq!(pk.block.state, -1);
        assert!(m.writes.is_empty());
        assert_eq!(
            m.logs,
            vec!["pause: pause_block: the game's pause code is not as expected (script pause): left as it is"]
        );

        let mut m = Mock::new();
        m.put(bits_at(), &K_BITS_WAS);
        m.put(script_at(), &K_SCRIPT_WAS);
        m.block_read(bits_at(), 4);
        let mut pk = PauseKeep::new();
        pk.prepare_block(&mut m);
        assert_eq!(pk.block.state, -1);
        assert_eq!(
            m.logs,
            vec!["pause: pause_block: the game's pause code is not as expected (pause bits): left as it is"]
        );

        let mut m = Mock::new();
        m.put(bits_at(), &K_BITS_WAS);
        m.put(script_at(), &K_SCRIPT_WAS);
        m.write_fail.insert(bits_at());
        let mut pk = PauseKeep::new();
        pk.prepare_block(&mut m);
        assert_eq!(pk.block.state, -1);
        assert_eq!(m.writes, vec![(bits_at(), K_BITS_NEW.to_vec())]);
        assert_eq!(
            m.logs,
            vec!["pause: pause_block: could not write the game's pause code: left as it is"]
        );

        let mut m = Mock::new();
        m.put(bits_at(), &K_BITS_WAS);
        m.put(script_at(), &K_SCRIPT_WAS);
        let mut pk = PauseKeep::new();
        pk.prepare_block(&mut m);
        assert_eq!(pk.block.state, 1);
        assert_eq!(pk.block.base, BASE);
        assert_eq!(m.writes, vec![(bits_at(), K_BITS_NEW.to_vec())]);
        assert_eq!(
            m.logs,
            vec![format!(
                "pause: pause_block: ready (the game's pause requests at game+0x{:X}, its script pause at game+0x{:X})",
                K_PAUSE_BITS, K_SCRIPT_PAUSE
            )]
        );
        let mut have = [0u8; 10];
        for (i, b) in have.iter_mut().enumerate() {
            *b = m.mem.get(&(bits_at() + i as u64)).copied().unwrap_or(0);
        }
        assert_eq!(have, K_BITS_NEW);

        let mut m = Mock::new();
        m.put(bits_at(), &K_BITS_NEW[..2]);
        m.put(script_at(), &K_SCRIPT_WAS);
        let mut pk = PauseKeep::new();
        pk.prepare_block(&mut m);
        assert_eq!(pk.block.state, 1);
        assert_eq!(pk.block.base, BASE);
        assert!(m.writes.is_empty());
        assert_eq!(
            m.logs,
            vec![format!(
                "pause: pause_block: ready (the game's pause requests at game+0x{:X}, its script pause at game+0x{:X})",
                K_PAUSE_BITS, K_SCRIPT_PAUSE
            )]
        );

        m.version = K_BUILD + 1;
        m.logs.clear();
        pk.prepare_block(&mut m);
        assert_eq!(pk.block.state, -1);
        assert_eq!(
            m.logs,
            vec!["pause: pause_block: not game build 1.0.2.1: the game's pause is left as it is"]
        );
    }

    #[test]
    fn set_block_writes_mask_and_script_byte() {
        let (mut m, mut pk) = ready();
        pk.set_block(&mut m, true);
        assert!(pk.block.on);
        assert_eq!(
            m.writes,
            vec![
                (bits_at() + 2, vec![0xFE]),
                (script_at(), vec![0xC3]),
            ]
        );
        assert_eq!(
            m.logs,
            vec!["pause: in a game: the game's pause (the menu among it) no longer stops the world (pause_block)"]
        );
        pk.set_block(&mut m, true);
        assert_eq!(m.writes.len(), 2);
        assert_eq!(m.logs.len(), 1);
        pk.set_block(&mut m, false);
        assert!(!pk.block.on);
        assert_eq!(
            m.writes,
            vec![
                (bits_at() + 2, vec![0xFE]),
                (script_at(), vec![0xC3]),
                (bits_at() + 2, vec![0xFF]),
                (script_at(), vec![0xC6]),
            ]
        );
        assert_eq!(
            m.logs[1],
            "pause: out of a game: the game pauses as it does on its own again"
        );
        pk.set_block(&mut m, false);
        assert_eq!(m.writes.len(), 4);

        let mut m2 = Mock::new();
        pk.block.state = -1;
        pk.set_block(&mut m2, true);
        assert!(!pk.block.on);
        assert!(m2.writes.is_empty());

        let (mut m, mut pk) = ready();
        m.write_fail.insert(bits_at() + 2);
        pk.set_block(&mut m, true);
        assert_eq!(pk.block.state, -1);
        assert!(!pk.block.on);
        assert_eq!(m.writes, vec![(bits_at() + 2, vec![0xFE])]);
        assert_eq!(
            m.logs,
            vec!["pause: pause_block: could not write the game's pause code: left as it is from now on"]
        );

        let (mut m, mut pk) = ready();
        m.write_fail.insert(script_at());
        pk.set_block(&mut m, true);
        assert_eq!(pk.block.state, -1);
        assert!(!pk.block.on);
        assert_eq!(
            m.writes,
            vec![
                (bits_at() + 2, vec![0xFE]),
                (script_at(), vec![0xC3]),
            ]
        );
        assert_eq!(
            m.logs,
            vec!["pause: pause_block: could not write the game's pause code: left as it is from now on"]
        );
    }

    #[test]
    fn menu_up_requires_ready_on_and_asking() {
        let mut pk = PauseKeep::new();
        pk.block.state = 1;
        pk.block.on = true;
        pk.block.asking = true;
        assert!(pk.menu_up());
        pk.block.asking = false;
        assert!(!pk.menu_up());
        pk.block.asking = true;
        pk.block.on = false;
        assert!(!pk.menu_up());
        pk.block.on = true;
        pk.block.state = -1;
        assert!(!pk.menu_up());
        pk.block.state = 0;
        assert!(!pk.menu_up());
    }

    #[test]
    fn watch_block_tracks_requests_and_logs_edges() {
        let (mut m, mut pk) = ready();
        pk.set_block(&mut m, true);
        m.logs.clear();
        m.request = 3;
        pk.watch_block(&mut m, 1000);
        assert!(pk.block.asking);
        assert_eq!(pk.block.asked_at, 1000);
        assert_eq!(pk.block.asks, 1);
        assert_eq!(m.request_reads, 1);
        assert_eq!(m.request_addr, BASE + u64::from(K_REQUESTS));
        assert_eq!(
            m.logs,
            vec!["pause: the game asked to pause (3 request(s); 1 time(s) so far): not let in, the world goes on"]
        );
        pk.watch_block(&mut m, 1500);
        assert_eq!(m.logs.len(), 1);
        assert_eq!(pk.block.asked_at, 1000);
        assert_eq!(pk.block.asks, 1);
        m.request = 0;
        pk.watch_block(&mut m, 2500);
        assert!(!pk.block.asking);
        assert_eq!(m.logs[1], "pause: the game's pause request ended after 1500 ms");
        pk.watch_block(&mut m, 2600);
        assert_eq!(m.logs.len(), 2);
        assert_eq!(pk.block.asks, 1);
        m.request = 9;
        pk.watch_block(&mut m, 4000);
        assert_eq!(
            m.logs[2],
            "pause: the game asked to pause (9 request(s); 2 time(s) so far): not let in, the world goes on"
        );
        assert_eq!(pk.block.asks, 2);
        assert_eq!(pk.block.asked_at, 4000);
        let reads = m.request_reads;
        m.request_fault = true;
        pk.watch_block(&mut m, 5000);
        assert!(pk.block.asking);
        assert_eq!(m.logs.len(), 3);
        assert_eq!(m.request_reads, reads + 1);
        m.request_fault = false;
        m.request = 0;
        pk.watch_block(&mut m, 5250);
        assert!(!pk.block.asking);
        assert_eq!(m.logs[3], "pause: the game's pause request ended after 1250 ms");
        let reads = m.request_reads;
        m.request = 4;
        pk.block.on = false;
        pk.watch_block(&mut m, 6000);
        pk.block.on = true;
        pk.block.state = -1;
        pk.watch_block(&mut m, 6000);
        assert_eq!(m.request_reads, reads);
        assert_eq!(m.logs.len(), 4);
    }

    #[test]
    fn keep_running_checks_natives_and_enables_thread() {
        for missing in [K_CAN_BE_PAUSED, K_THIS_THREAD] {
            let mut m = Mock::new();
            m.natives.insert(K_CAN_BE_PAUSED);
            m.natives.insert(K_THIS_THREAD);
            m.natives.remove(&missing);
            m.ints.insert(K_THIS_THREAD, 55);
            let mut pk = PauseKeep::new();
            pk.keep_running(&mut m);
            assert!(pk.state.keep_broken);
            assert!(pk.state.checked);
            assert!(m.int_calls.is_empty());
            assert_eq!(
                m.logs,
                vec!["pause: SET_THIS_SCRIPT_CAN_BE_PAUSED or GET_ID_OF_THIS_THREAD is not in this game: our pass stops with the game's pause"]
            );
            pk.keep_running(&mut m);
            assert_eq!(m.logs.len(), 1);
            assert!(m.int_calls.is_empty());
        }

        let mut m = Mock::new();
        m.natives.insert(K_CAN_BE_PAUSED);
        m.natives.insert(K_THIS_THREAD);
        let mut pk = PauseKeep::new();
        pk.keep_running(&mut m);
        assert!(pk.state.checked);
        assert!(!pk.state.keep_broken);
        assert_eq!(pk.state.thread, 0);
        assert_eq!(m.int_calls, vec![K_THIS_THREAD]);
        assert!(m.bool_calls.is_empty());
        assert!(m.logs.is_empty());
        m.ints.insert(K_THIS_THREAD, 0);
        pk.keep_running(&mut m);
        m.ints.insert(K_THIS_THREAD, -4);
        pk.keep_running(&mut m);
        assert!(m.bool_calls.is_empty());
        assert!(m.logs.is_empty());
        m.ints.insert(K_THIS_THREAD, 55);
        pk.keep_running(&mut m);
        assert_eq!(m.bool_calls, vec![(K_CAN_BE_PAUSED, false)]);
        assert_eq!(pk.state.thread, 55);
        assert_eq!(
            m.logs,
            vec!["pause: game script thread 55 (the one our pass runs in) set not to pause with the game"]
        );
        assert_eq!(m.int_calls.len(), 4);
        pk.keep_running(&mut m);
        assert_eq!(m.bool_calls.len(), 1);
        assert_eq!(m.logs.len(), 1);
        assert_eq!(m.int_calls.len(), 5);
        m.ints.insert(K_THIS_THREAD, 60);
        pk.keep_running(&mut m);
        assert_eq!(m.bool_calls.len(), 2);
        assert_eq!(m.bool_calls[1], (K_CAN_BE_PAUSED, false));
        assert_eq!(pk.state.thread, 60);
        assert_eq!(
            m.logs[1],
            "pause: game script thread 60 (the one our pass runs in) set not to pause with the game (ViceHook moved us from another one)"
        );

        let mut m = Mock::new();
        m.natives.insert(K_CAN_BE_PAUSED);
        m.natives.insert(K_THIS_THREAD);
        m.ints.insert(K_THIS_THREAD, 55);
        m.bool_faults.insert(K_CAN_BE_PAUSED);
        let mut pk = PauseKeep::new();
        pk.keep_running(&mut m);
        assert!(pk.state.keep_broken);
        assert_eq!(pk.state.thread, 0);
        assert_eq!(
            m.logs,
            vec!["pause: SET_THIS_SCRIPT_CAN_BE_PAUSED faulted (guarded): not called again; our pass stops with the game's pause"]
        );
        pk.keep_running(&mut m);
        assert_eq!(m.bool_calls.len(), 1);
        assert_eq!(m.int_calls.len(), 1);
        assert_eq!(m.logs.len(), 1);

        let mut m = Mock::new();
        m.natives.insert(K_CAN_BE_PAUSED);
        m.natives.insert(K_THIS_THREAD);
        m.ints.insert(K_THIS_THREAD, 7);
        let mut pk = PauseKeep::new();
        pk.cfg.pause_keep_running = false;
        pk.state.thread = 7;
        pk.keep_running(&mut m);
        assert_eq!(m.bool_calls, vec![(K_CAN_BE_PAUSED, true)]);
        assert_eq!(pk.state.thread, 0);
        assert_eq!(
            m.logs,
            vec!["pause: pause_keep_running=0: game script thread 7 pauses with the game again"]
        );
        pk.keep_running(&mut m);
        assert_eq!(m.bool_calls.len(), 1);
        assert_eq!(m.logs.len(), 1);
        m.ints.insert(K_THIS_THREAD, 8);
        pk.state.thread = 7;
        m.logs.clear();
        pk.keep_running(&mut m);
        assert_eq!(m.bool_calls.len(), 1);
        assert_eq!(pk.state.thread, 7);
        assert!(m.logs.is_empty());
        m.ints.insert(K_THIS_THREAD, 7);
        m.bool_faults.insert(K_CAN_BE_PAUSED);
        pk.keep_running(&mut m);
        assert_eq!(pk.state.thread, 0);
        assert_eq!(m.bool_calls.len(), 2);
        assert_eq!(m.bool_calls[1], (K_CAN_BE_PAUSED, true));
        assert_eq!(
            m.logs,
            vec!["pause: pause_keep_running=0: game script thread 7 pauses with the game again"]
        );
        pk.keep_running(&mut m);
        assert_eq!(m.bool_calls.len(), 2);
        assert_eq!(m.logs.len(), 1);
    }

    #[test]
    fn step_prepares_block_when_configured() {
        let mut m = Mock::new();
        m.put(bits_at(), &K_BITS_WAS);
        m.put(script_at(), &K_SCRIPT_WAS);
        m.ints.insert(K_GAME_TIMER, 100);
        let mut pk = PauseKeep::new();
        pk.state.keep_broken = true;
        pk.step(&mut m, false, -1, 1000);
        assert_eq!(pk.block.state, 1);
        assert!(!pk.block.on);
        assert_eq!(m.writes, vec![(bits_at(), K_BITS_NEW.to_vec())]);
        assert_eq!(m.loading_calls, 0);
        assert_eq!(
            m.logs,
            vec![format!(
                "pause: pause_block: ready (the game's pause requests at game+0x{:X}, its script pause at game+0x{:X})",
                K_PAUSE_BITS, K_SCRIPT_PAUSE
            )]
        );

        let mut m = Mock::new();
        m.put(bits_at(), &K_BITS_WAS);
        m.put(script_at(), &K_SCRIPT_WAS);
        m.ints.insert(K_GAME_TIMER, 100);
        let mut pk = PauseKeep::new();
        pk.state.keep_broken = true;
        pk.cfg.pause_block = false;
        pk.step(&mut m, false, -1, 1000);
        assert_eq!(pk.block.state, 0);
        assert!(m.writes.is_empty());
        assert!(m.logs.is_empty());

        let mut m = Mock::new();
        m.put(bits_at(), &K_BITS_WAS);
        m.put(script_at(), &K_SCRIPT_WAS);
        m.ints.insert(K_GAME_TIMER, 100);
        let mut pk = PauseKeep::new();
        pk.state.keep_broken = true;
        pk.block.state = -1;
        pk.step(&mut m, false, -1, 1000);
        assert_eq!(pk.block.state, -1);
        assert!(m.writes.is_empty());
        assert!(m.logs.is_empty());
    }

    #[test]
    fn step_sets_block_from_in_game_state() {
        let (mut m, mut pk) = ready();
        pk.state.keep_broken = true;
        m.ints.insert(K_GAME_TIMER, 100);
        pk.step(&mut m, true, 5, 1000);
        assert!(pk.block.on);
        assert_eq!(
            m.writes,
            vec![
                (bits_at() + 2, vec![0xFE]),
                (script_at(), vec![0xC3]),
            ]
        );
        assert_eq!(m.loading_calls, 2);
        assert_eq!(
            m.logs,
            vec!["pause: in a game: the game's pause (the menu among it) no longer stops the world (pause_block)"]
        );

        m.writes.clear();
        m.logs.clear();
        m.loading = true;
        pk.step(&mut m, true, 5, 1033);
        assert!(!pk.block.on);
        assert_eq!(
            m.writes,
            vec![
                (bits_at() + 2, vec![0xFF]),
                (script_at(), vec![0xC6]),
            ]
        );
        assert_eq!(
            m.logs,
            vec!["pause: out of a game: the game pauses as it does on its own again"]
        );
        assert_eq!(m.loading_calls, 4);

        m.loading = false;
        m.writes.clear();
        m.logs.clear();
        pk.set_block(&mut m, true);
        m.writes.clear();
        m.logs.clear();
        pk.step(&mut m, true, -1, 1066);
        assert!(!pk.block.on);
        assert_eq!(
            m.writes,
            vec![
                (bits_at() + 2, vec![0xFF]),
                (script_at(), vec![0xC6]),
            ]
        );
        assert_eq!(m.logs.len(), 1);

        m.writes.clear();
        m.logs.clear();
        pk.set_block(&mut m, true);
        m.writes.clear();
        m.logs.clear();
        pk.step(&mut m, false, 5, 1099);
        assert!(!pk.block.on);
        assert_eq!(m.writes.len(), 2);

        m.writes.clear();
        m.logs.clear();
        pk.set_block(&mut m, true);
        m.writes.clear();
        m.logs.clear();
        pk.cfg.pause_block = false;
        pk.step(&mut m, true, 5, 1132);
        assert!(!pk.block.on);
        assert_eq!(
            m.writes,
            vec![
                (bits_at() + 2, vec![0xFF]),
                (script_at(), vec![0xC6]),
            ]
        );
        assert_eq!(
            m.logs,
            vec!["pause: out of a game: the game pauses as it does on its own again"]
        );
        pk.cfg.pause_block = true;
        m.writes.clear();
        m.logs.clear();
        pk.step(&mut m, true, 5, 1165);
        assert!(pk.block.on);
        assert_eq!(
            m.writes,
            vec![
                (bits_at() + 2, vec![0xFE]),
                (script_at(), vec![0xC3]),
            ]
        );
        assert_eq!(
            m.logs,
            vec!["pause: in a game: the game's pause (the menu among it) no longer stops the world (pause_block)"]
        );
    }

    #[test]
    fn step_timer_fault_logs_once_and_returns() {
        let (mut m, mut pk) = ready();
        pk.state.keep_broken = true;
        pk.set_block(&mut m, true);
        m.logs.clear();
        m.writes.clear();
        pk.step(&mut m, true, 5, 1000);
        assert!(pk.state.timer_broken);
        assert_eq!(
            m.logs,
            vec!["pause: GET_GAME_TIMER faulted (guarded): the pause is not watched"]
        );
        assert_eq!(m.loading_calls, 1);
        assert_eq!(m.int_calls, vec![K_GAME_TIMER]);
        assert!(m.bool_calls.is_empty());
        pk.step(&mut m, true, 5, 1033);
        assert_eq!(m.logs.len(), 1);
        assert_eq!(m.int_calls, vec![K_GAME_TIMER]);
        assert_eq!(m.loading_calls, 2);
        assert!(m.bool_calls.is_empty());
    }

    #[test]
    fn step_clock_stopped_going_and_stuck_logs() {
        let (mut m, mut pk) = ready();
        pk.state.keep_broken = true;
        m.natives.insert(K_SET_GAME_PAUSED);
        m.ints.insert(K_GAME_TIMER, 5000);
        pk.set_block(&mut m, true);
        m.logs.clear();
        m.writes.clear();
        pk.step(&mut m, true, 7, 1000);
        assert!(m.logs.is_empty());
        assert!(m.bool_calls.is_empty());
        let mut now = 1000u64;
        let mut stopped_now = 0u64;
        for _ in 0..50 {
            now += 33;
            pk.step(&mut m, true, 7, now);
            if pk.state.pauses > 0 {
                stopped_now = now;
                break;
            }
        }
        assert!(stopped_now > 0);
        assert!(pk.state.watch.paused);
        assert_eq!(pk.state.pauses, 1);
        assert_eq!(pk.state.calls, 1);
        assert_eq!(pk.state.hold_until, stopped_now + 1000);
        assert_eq!(
            m.logs,
            vec![format!(
                "pause: the game's clock stopped {} ms ago (paused, 1 so far) and our pass still runs; SET_GAME_PAUSED(FALSE) to keep the world going",
                stopped_now - pk.state.watch.paused_at
            )]
        );
        assert_eq!(m.bool_calls, vec![(K_SET_GAME_PAUSED, false)]);

        let mut stuck = None;
        for _ in 0..200 {
            now += 33;
            pk.step(&mut m, true, 7, now);
            if m.logs.len() > 1 {
                stuck = Some(m.logs.last().unwrap().clone());
                break;
            }
        }
        let stuck = stuck.expect("stuck log");
        assert!(now - pk.state.watch.paused_at > 3000);
        assert_eq!(
            stuck,
            format!(
                "pause: {} calls of SET_GAME_PAUSED(FALSE) and the game's clock still stands after 3 s: it does not unpause this game (pause_world_runs=0 stops trying)",
                pk.state.calls
            )
        );
        assert_eq!(pk.state.calls, 1 + ((now - stopped_now) / 33) as i32);
        assert_eq!(m.bool_calls.len(), pk.state.calls as usize);
        assert_eq!(m.logs.len(), 2);
        let calls_at_stuck = pk.state.calls;
        for _ in 0..3 {
            now += 33;
            pk.step(&mut m, true, 7, now);
        }
        assert_eq!(m.logs.len(), 2);
        assert_eq!(pk.state.calls, calls_at_stuck + 3);
        assert_eq!(m.bool_calls.len(), pk.state.calls as usize);

        let last_stopped_step = now;
        assert_eq!(pk.state.hold_until, last_stopped_step + 1000);
        let calls_before_going = pk.state.calls;
        let paused_at = pk.state.watch.paused_at;
        now += 33;
        m.ints.insert(K_GAME_TIMER, 5033);
        pk.step(&mut m, true, 7, now);
        assert!(!pk.state.watch.paused);
        assert_eq!(
            m.logs[2],
            format!(
                "pause: the game's clock going again after {} ms ({} calls of SET_GAME_PAUSED(FALSE))",
                now - paused_at,
                calls_before_going
            )
        );
        assert_eq!(pk.state.calls, calls_before_going + 1);
        assert_eq!(m.bool_calls.len(), pk.state.calls as usize);
        let hold = pk.state.hold_until;
        assert_eq!(hold, last_stopped_step + 1000);

        now = hold - 1;
        let game = pk.state.watch.last_game + (now - pk.state.watch.last_wall) as i64;
        m.ints.insert(K_GAME_TIMER, game as i32);
        pk.step(&mut m, true, 7, now);
        assert_eq!(pk.state.calls, calls_before_going + 2);
        assert_eq!(m.bool_calls.len(), pk.state.calls as usize);
        assert_eq!(m.logs.len(), 3);

        let calls_before_hold = pk.state.calls;
        now = hold;
        let game = pk.state.watch.last_game + (now - pk.state.watch.last_wall) as i64;
        m.ints.insert(K_GAME_TIMER, game as i32);
        pk.step(&mut m, true, 7, now);
        assert_eq!(pk.state.calls, calls_before_hold);
        assert_eq!(m.bool_calls.len(), pk.state.calls as usize);
        assert_eq!(m.logs.len(), 3);
    }

    #[test]
    fn step_stopped_log_names_pause_world_runs_and_unpause_broken() {
        let (mut m, mut pk) = ready();
        pk.state.keep_broken = true;
        pk.cfg.pause_world_runs = false;
        let stop_now = drive_stopped(&mut m, &mut pk);
        assert_eq!(pk.state.pauses, 1);
        assert_eq!(pk.state.calls, 0);
        assert!(m.bool_calls.is_empty());
        assert_eq!(
            m.logs,
            vec![format!(
                "pause: the game's clock stopped {} ms ago (paused, 1 so far) and our pass still runs; the world stays paused (pause_world_runs=0)",
                stop_now - pk.state.watch.paused_at
            )]
        );
        pk.step(&mut m, true, 7, stop_now + 33);
        assert!(m.bool_calls.is_empty());
        assert_eq!(m.logs.len(), 1);

        let (mut m, mut pk) = ready();
        pk.state.keep_broken = true;
        pk.state.unpause_broken = true;
        let stop_now = drive_stopped(&mut m, &mut pk);
        assert_eq!(pk.state.pauses, 1);
        assert_eq!(pk.state.calls, 0);
        assert!(m.bool_calls.is_empty());
        assert_eq!(
            m.logs,
            vec![format!(
                "pause: the game's clock stopped {} ms ago (paused, 1 so far) and our pass still runs; SET_GAME_PAUSED does not work here: the world stays paused",
                stop_now - pk.state.watch.paused_at
            )]
        );
        assert_eq!(pk.state.hold_until, stop_now + 1000);
        pk.step(&mut m, true, 7, stop_now + 33);
        assert_eq!(m.logs.len(), 1);
        assert!(m.bool_calls.is_empty());
    }

    #[test]
    fn step_unpause_native_missing_and_fault() {
        let (mut m, mut pk) = ready();
        pk.state.keep_broken = true;
        let stop_now = drive_stopped(&mut m, &mut pk);
        assert!(pk.state.unpause_broken);
        assert_eq!(pk.state.calls, 0);
        assert!(m.bool_calls.is_empty());
        assert_eq!(m.logs.len(), 2);
        assert_eq!(
            m.logs[0],
            format!(
                "pause: the game's clock stopped {} ms ago (paused, 1 so far) and our pass still runs; SET_GAME_PAUSED(FALSE) to keep the world going",
                stop_now - pk.state.watch.paused_at
            )
        );
        assert_eq!(
            m.logs[1],
            "pause: SET_GAME_PAUSED is not in this game: the world stays paused under the menu"
        );
        pk.step(&mut m, true, 7, stop_now + 33);
        assert_eq!(m.logs.len(), 2);
        assert!(m.bool_calls.is_empty());

        let (mut m, mut pk) = ready();
        pk.state.keep_broken = true;
        m.natives.insert(K_SET_GAME_PAUSED);
        m.bool_faults.insert(K_SET_GAME_PAUSED);
        let stop_now = drive_stopped(&mut m, &mut pk);
        assert!(pk.state.unpause_broken);
        assert_eq!(pk.state.calls, 0);
        assert_eq!(m.bool_calls, vec![(K_SET_GAME_PAUSED, false)]);
        assert_eq!(m.logs.len(), 2);
        assert_eq!(
            m.logs[1],
            "pause: SET_GAME_PAUSED faulted (guarded): not called again; the world stays paused under the menu"
        );
        pk.step(&mut m, true, 7, stop_now + 33);
        assert_eq!(m.bool_calls.len(), 1);
        assert_eq!(m.logs.len(), 2);
        assert_eq!(pk.state.calls, 0);
    }

    #[test]
    fn step_logs_slept_and_watch_counters() {
        let mut m = Mock::new();
        m.natives.insert(K_CAN_BE_PAUSED);
        m.natives.insert(K_THIS_THREAD);
        m.ints.insert(K_THIS_THREAD, 5);
        m.ints.insert(K_GAME_TIMER, 100);
        let mut pk = PauseKeep::new();
        pk.cfg.pause_block = false;
        pk.step(&mut m, true, 9, 0);
        assert_eq!(pk.state.thread, 5);
        assert_eq!(m.loading_calls, 2);
        assert_eq!(m.logs, vec!["pause: game script thread 5 (the one our pass runs in) set not to pause with the game"]);
        assert_eq!(m.bool_calls, vec![(K_CAN_BE_PAUSED, false)]);
        m.ints.insert(K_GAME_TIMER, 130);
        pk.step(&mut m, true, 9, 4700);
        assert_eq!(pk.state.slept, 1);
        assert_eq!(pk.state.watch.gap_ms, 4700);
        assert_eq!(pk.state.watch.game_ms, 30);
        assert_eq!(m.logs.len(), 2);
        assert_eq!(
            m.logs[1],
            "pause: our pass did not run for 4700 ms and the game's clock moved 30 ms: the game paused us with it (1 so far; pause_keep_running 1, thread set 5)"
        );
        assert_eq!(m.loading_calls, 4);
        assert_eq!(m.bool_calls, vec![(K_CAN_BE_PAUSED, false)]);

        let mut m = Mock::new();
        m.natives.insert(K_CAN_BE_PAUSED);
        m.natives.insert(K_THIS_THREAD);
        m.ints.insert(K_GAME_TIMER, 100);
        let mut pk = PauseKeep::new();
        pk.cfg.pause_block = false;
        pk.cfg.pause_keep_running = false;
        pk.step(&mut m, true, 9, 0);
        assert!(pk.state.thread == 0);
        assert!(m.bool_calls.is_empty());
        assert!(m.logs.is_empty());
        m.ints.insert(K_GAME_TIMER, 130);
        pk.step(&mut m, true, 9, 4700);
        assert_eq!(pk.state.slept, 1);
        assert_eq!(
            m.logs,
            vec!["pause: our pass did not run for 4700 ms and the game's clock moved 30 ms: the game paused us with it (1 so far; pause_keep_running 0, thread set 0)".to_string()]
        );
        assert!(m.bool_calls.is_empty());
    }
}
