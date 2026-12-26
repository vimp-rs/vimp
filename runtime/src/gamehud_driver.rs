use crate::gamehud::{self, Hold};

pub const K_BUILD: u32 = gamehud::K_BUILD;
pub const K_PROFILE_HOLDER: u64 = gamehud::K_PROFILE_HOLDER as u64;
pub const K_SETTINGS_GETTER: u64 = gamehud::K_SETTINGS_GETTER as u64;
pub const K_GETTER_SLOT: u64 = gamehud::K_GETTER_SLOT as u64;
pub const K_SETTINGS_AT: u64 = gamehud::K_SETTINGS_AT as u64;
pub const K_SETTINGS_SIZE: usize = gamehud::K_SETTINGS_SIZE;
pub const K_PTR_BYTES: u64 = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameHud {
    pub fault: bool,
    pub shown: u8,
    pub getter: u64,
}

impl Default for GameHud {
    fn default() -> Self {
        GameHud {
            fault: false,
            shown: 0,
            getter: 0,
        }
    }
}

impl GameHud {
    pub fn new() -> GameHud {
        GameHud::default()
    }
}

pub trait Host {
    fn log(&mut self, line: String);
    fn game_base(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn read_u64(&mut self, addr: u64) -> Option<u64>;
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn write_bytes(&mut self, addr: u64, data: &[u8]) -> bool;
}

pub fn guarded_game_hud<H: Host>(
    host: &mut H,
    st: &mut GameHud,
    hold: &mut Hold,
    packs_off: u8,
) -> i32 {
    let base = host.game_base();
    let Some(holder) = host.read_u64(base.wrapping_add(K_PROFILE_HOLDER)) else {
        return -1;
    };
    if holder == 0 {
        return 0;
    }
    let Some(settings) = host.read_u64(holder.wrapping_add(8)) else {
        return -1;
    };
    if settings == 0 {
        return 0;
    }
    let Some(vt) = host.read_u64(settings) else {
        return -1;
    };
    if vt == 0 {
        return -1;
    }
    let Some(getter_fn) = host.read_u64(vt.wrapping_add(K_GETTER_SLOT.wrapping_mul(K_PTR_BYTES))) else {
        return -1;
    };
    st.getter = getter_fn.wrapping_sub(base);
    if st.getter != K_SETTINGS_GETTER {
        return -1;
    }
    let at = settings.wrapping_add(K_SETTINGS_AT);
    let mut buf = [0u8; K_SETTINGS_SIZE];
    if !host.read_bytes(at, &mut buf) {
        return -1;
    }
    if !hold.apply(&mut buf, packs_off) {
        return -1;
    }
    if !host.write_bytes(at, &buf) {
        return -1;
    }
    1
}

pub fn game_hud_step<H: Host>(host: &mut H, st: &mut GameHud, hold: &mut Hold, off: u8) {
    if st.fault || (off == 0 && st.shown == 0) {
        return;
    }
    let version = host.game_version();
    if version != K_BUILD {
        st.fault = true;
        host.log(
            "gamehud: vimp_game_*: only game build 1.0.2.1 is known, the game's own displays stay"
                .to_string(),
        );
        return;
    }
    let r = guarded_game_hud(host, st, hold, off);
    if r < 0 {
        st.fault = true;
        let getter = st.getter;
        host.log(format!(
            "gamehud: vimp_game_*: the game's settings are not where build 1.0.2.1 has them (getter +0x{:X}), the game's own displays stay",
            getter
        ));
        return;
    }
    if r == 0 || off == st.shown {
        return;
    }
    st.shown = off;
    if off == 0 {
        host.log("gamehud: the player's own interface settings are back".to_string());
        return;
    }
    let mut names = String::new();
    for p in 0..gamehud::K_PACK_COUNT {
        if off & (1u8 << p) != 0 {
            if !names.is_empty() {
                names.push_str(", ");
            }
            names.push_str(gamehud::K_PACK_CONVAR[p]);
        }
    }
    host.log(format!(
        "gamehud: off on this server: {} ({} of the player's interface settings)",
        names,
        gamehud::count_off(off)
    ));
}

pub fn game_hud_restore<H: Host>(host: &mut H, st: &mut GameHud, hold: &mut Hold) {
    if hold.any() && !st.fault {
        guarded_game_hud(host, st, hold, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        logs: Vec<String>,
        base: u64,
        version: u32,
        memory: Vec<(u64, u64)>,
        regions: Vec<(u64, Vec<u8>)>,
        writes: Vec<(u64, Vec<u8>)>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                logs: Vec::new(),
                base: 0x1_4000_0000,
                version: K_BUILD,
                memory: Vec::new(),
                regions: Vec::new(),
                writes: Vec::new(),
            }
        }

        fn set_ptr(&mut self, addr: u64, value: u64) {
            self.memory.retain(|(a, _)| *a != addr);
            self.memory.push((addr, value));
        }

        fn valid_hud(&mut self) -> (u64, u64) {
            let holder = 0x2000_0000;
            let settings = 0x3000_0000;
            let vt = 0x3000_1000;
            self.set_ptr(self.base + K_PROFILE_HOLDER, holder);
            self.set_ptr(holder + 8, settings);
            self.set_ptr(settings, vt);
            self.set_ptr(vt + K_GETTER_SLOT * K_PTR_BYTES, self.base + K_SETTINGS_GETTER);
            let mut block = vec![1u8; K_SETTINGS_SIZE];
            block[0x330] = 1;
            block[0x340] = 1;
            self.regions.push((settings + K_SETTINGS_AT, block));
            (settings + K_SETTINGS_AT, settings)
        }

        fn block(&self, addr: u64) -> &[u8] {
            &self.regions.iter().find(|(a, _)| *a == addr).unwrap().1
        }
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn game_base(&mut self) -> u64 {
            self.base
        }
        fn game_version(&mut self) -> u32 {
            self.version
        }
        fn read_u64(&mut self, addr: u64) -> Option<u64> {
            self.memory
                .iter()
                .find(|(a, _)| *a == addr)
                .map(|(_, v)| *v)
        }
        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            for (base, data) in &self.regions {
                if addr >= *base && addr - *base + out.len() as u64 <= data.len() as u64 {
                    let off = (addr - *base) as usize;
                    out.copy_from_slice(&data[off..off + out.len()]);
                    return true;
                }
            }
            false
        }
        fn write_bytes(&mut self, addr: u64, data: &[u8]) -> bool {
            for (base, region) in self.regions.iter_mut() {
                if addr >= *base && addr - *base + data.len() as u64 <= region.len() as u64 {
                    let off = (addr - *base) as usize;
                    region[off..off + data.len()].copy_from_slice(data);
                    self.writes.push((addr, data.to_vec()));
                    return true;
                }
            }
            false
        }
    }

    #[test]
    fn guarded_reads_pointers_and_getter_then_applies_and_restores_settings() {
        let mut h = Mock::new();
        let mut st = GameHud::new();
        let mut hold = Hold::default();
        let (at, _settings) = h.valid_hud();
        assert_eq!(guarded_game_hud(&mut h, &mut st, &mut hold, 0b10101), 1);
        assert_eq!(st.getter, K_SETTINGS_GETTER);
        let b = h.block(at);
        for s in gamehud::K_SETTINGS.iter() {
            let expected = if 0b10101 & gamehud::bit(s.pack) != 0 {
                s.off
            } else {
                1
            };
            assert_eq!(b[s.at as usize], expected);
        }
        assert_eq!(h.writes.len(), 1);
        assert_eq!(h.writes[0].0, at);
        assert!(hold.any());

        assert_eq!(guarded_game_hud(&mut h, &mut st, &mut hold, 0), 1);
        let b = h.block(at);
        assert!(b.iter().all(|v| *v == 1));
        assert!(!hold.any());
        assert_eq!(h.writes.len(), 2);
    }

    #[test]
    fn guarded_returns_zero_for_null_holder_or_settings_and_minus_one_for_faults() {
        let mut h = Mock::new();
        let mut st = GameHud::new();
        let mut hold = Hold::default();
        assert_eq!(guarded_game_hud(&mut h, &mut st, &mut hold, 1), -1);

        h.set_ptr(h.base + K_PROFILE_HOLDER, 0);
        assert_eq!(guarded_game_hud(&mut h, &mut st, &mut hold, 1), 0);
        assert_eq!(st.getter, 0);

        h.memory.clear();
        let holder = 0x2000_0000;
        h.set_ptr(h.base + K_PROFILE_HOLDER, holder);
        assert_eq!(guarded_game_hud(&mut h, &mut st, &mut hold, 1), -1);
        h.set_ptr(holder + 8, 0);
        assert_eq!(guarded_game_hud(&mut h, &mut st, &mut hold, 1), 0);

        h.memory.clear();
        let settings = 0x3000_0000;
        h.set_ptr(h.base + K_PROFILE_HOLDER, holder);
        h.set_ptr(holder + 8, settings);
        assert_eq!(guarded_game_hud(&mut h, &mut st, &mut hold, 1), -1);
        h.set_ptr(settings, 0);
        assert_eq!(guarded_game_hud(&mut h, &mut st, &mut hold, 1), -1);
        assert_eq!(st.getter, 0);

        let vt = 0x3000_1000;
        h.set_ptr(settings, vt);
        assert_eq!(guarded_game_hud(&mut h, &mut st, &mut hold, 1), -1);
        assert_eq!(st.getter, 0);

        h.set_ptr(vt + K_GETTER_SLOT * K_PTR_BYTES, h.base + 0x1234);
        assert_eq!(guarded_game_hud(&mut h, &mut st, &mut hold, 1), -1);
        assert_eq!(st.getter, 0x1234);
        assert!(h.writes.is_empty());
    }

    #[test]
    fn guarded_rejects_out_of_range_values_without_writing() {
        let mut h = Mock::new();
        let mut st = GameHud::new();
        let mut hold = Hold::default();
        let (at, _) = h.valid_hud();
        for (base, region) in h.regions.iter_mut() {
            if *base == at {
                region[0x348] = 4;
            }
        }
        assert_eq!(guarded_game_hud(&mut h, &mut st, &mut hold, 0b10), -1);
        assert!(h.writes.is_empty());
        assert!(!hold.any());
        assert_eq!(h.block(at)[0x348], 4);
    }

    #[test]
    fn step_logs_build_mismatch_missing_settings_pack_names_and_back_line() {
        let mut h = Mock::new();
        let mut st = GameHud::new();
        let mut hold = Hold::default();
        h.version = 1234;
        game_hud_step(&mut h, &mut st, &mut hold, 0);
        assert!(h.logs.is_empty());
        game_hud_step(&mut h, &mut st, &mut hold, 1);
        assert!(st.fault);
        assert_eq!(
            h.logs,
            vec!["gamehud: vimp_game_*: only game build 1.0.2.1 is known, the game's own displays stay"]
        );
        game_hud_step(&mut h, &mut st, &mut hold, 1);
        assert_eq!(h.logs.len(), 1);

        let mut h = Mock::new();
        let mut st = GameHud::new();
        let mut hold = Hold::default();
        h.version = K_BUILD;
        h.set_ptr(h.base + K_PROFILE_HOLDER, 0);
        game_hud_step(&mut h, &mut st, &mut hold, 1);
        assert!(!st.fault);
        assert!(h.logs.is_empty());
        assert_eq!(st.shown, 0);

        let mut h = Mock::new();
        let mut st = GameHud::new();
        let mut hold = Hold::default();
        let _ = h.valid_hud();
        game_hud_step(&mut h, &mut st, &mut hold, 0b10101);
        assert_eq!(
            h.logs,
            vec!["gamehud: off on this server: vimp_game_hud, vimp_game_notifications, vimp_game_controls (24 of the player's interface settings)"]
        );
        assert_eq!(st.shown, 0b10101);
        game_hud_step(&mut h, &mut st, &mut hold, 0b10101);
        assert_eq!(h.logs.len(), 1);
        game_hud_step(&mut h, &mut st, &mut hold, 0);
        assert_eq!(
            h.logs[1],
            "gamehud: the player's own interface settings are back"
        );
        assert_eq!(st.shown, 0);
    }

    #[test]
    fn step_logs_getter_mismatch_with_relative_hex_and_latches_fault() {
        let mut h = Mock::new();
        let mut st = GameHud::new();
        let mut hold = Hold::default();
        let (_, settings) = h.valid_hud();
        let vt = 0x3000_1000;
        h.set_ptr(vt + K_GETTER_SLOT * K_PTR_BYTES, h.base + 0x5073B00);
        let _ = settings;
        game_hud_step(&mut h, &mut st, &mut hold, 1);
        assert!(st.fault);
        assert_eq!(st.getter, 0x5073B00);
        assert_eq!(
            h.logs,
            vec!["gamehud: vimp_game_*: the game's settings are not where build 1.0.2.1 has them (getter +0x5073B00), the game's own displays stay"]
        );
        h.logs.clear();
        let mut hold2 = Hold::default();
        hold2.held[0] = true;
        game_hud_restore(&mut h, &mut st, &mut hold2);
        assert!(h.logs.is_empty());
        assert!(h.writes.is_empty());
    }

    #[test]
    fn restore_applies_zero_only_when_holding_and_not_faulted() {
        let mut h = Mock::new();
        let mut st = GameHud::new();
        let mut hold = Hold::default();
        let (at, _) = h.valid_hud();
        game_hud_restore(&mut h, &mut st, &mut hold);
        assert!(h.writes.is_empty());

        game_hud_step(&mut h, &mut st, &mut hold, 0b1000);
        assert!(hold.any());
        let b = h.block(at);
        assert_eq!(b[0x37C], 0);
        assert_eq!(b[0x318], 1);
        assert_eq!(b[0x371], 1);
        game_hud_restore(&mut h, &mut st, &mut hold);
        assert!(!hold.any());
        assert_eq!(h.block(at)[0x37C], 1);
        assert_eq!(h.block(at)[0x318], 1);
        assert_eq!(h.writes.len(), 2);
    }
}
