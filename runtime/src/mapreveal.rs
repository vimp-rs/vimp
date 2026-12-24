pub const K_BUILD: u32 = 1_794_606_036;
pub const K_MAP_APP_HASH: u32 = 0x8646_B488;
pub const K_UI_APP_MGR_PTR_RVA: u32 = 0x0999_ABD8;
pub const K_UI_APP_INIT_RVA: u32 = 0x04EC_8B40;
pub const K_IS_MAP_ACTIVE_RVA: u32 = 0x04EC_8A80;
pub const K_PARAMS_INIT_RVA: u32 = 0x0230_9DB0;
pub const K_LAUNCH_UI_APP_RVA: u32 = 0x0230_98C0;
pub const K_CLOSE_UI_APP_RVA: u32 = 0x0230_8A30;
pub const K_CAP_AT: u32 = 0x0AB5_D228;
pub const K_TABLE_AT: u32 = 0x0AB5_D230;
pub const K_MAP: u32 = 0x3654_8962;
pub const K_REVEAL_VOLUME: u64 = 0xD914_996C_7138_7FF6;
pub const K_SHOULD_UPDATE: u64 = 0x0815_AC2C_9CD5_5EF4;
pub const K_PER_PASS: u32 = 512;
pub const K_AGAIN_MS: u64 = 5 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Site {
    pub name: &'static str,
    pub rva: u32,
    pub n: u8,
    pub bytes: [u8; 24],
}

pub const SITES: [Site; 5] = [
    Site {
        name: "UI_APP_INIT",
        rva: K_UI_APP_INIT_RVA,
        n: 16,
        bytes: [
            0xE9, 0x1B, 0x00, 0x00, 0x00, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC,
            0xCC, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
    },
    Site {
        name: "IS_MAP_ACTIVE",
        rva: K_IS_MAP_ACTIVE_RVA,
        n: 24,
        bytes: [
            0x48, 0x83, 0xEC, 0x28, 0xE8, 0xB7, 0x00, 0x00, 0x00, 0xE8, 0xC2, 0x00, 0x00, 0x00, 0x0F, 0xB7,
            0x50, 0x28, 0x48, 0x8B, 0x48, 0x20, 0x41, 0xB8,
        ],
    },
    Site {
        name: "UI_APP_PARAMS_INIT",
        rva: K_PARAMS_INIT_RVA,
        n: 23,
        bytes: [
            0x48, 0x89, 0xC8, 0xC5, 0xF8, 0x57, 0xC0, 0x48, 0xC7, 0x41, 0x10, 0x00, 0x00, 0x00, 0x00, 0xC5,
            0xF8, 0x11, 0x01, 0x89, 0x51, 0x18, 0xC3, 0,
        ],
    },
    Site {
        name: "LAUNCH_UI_APP",
        rva: K_LAUNCH_UI_APP_RVA,
        n: 24,
        bytes: [
            0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x70, 0x89, 0xD0, 0x8A, 0x94, 0x24, 0xB0, 0x00, 0x00, 0x00,
            0x8A, 0x9C, 0x24, 0xB8, 0x00, 0x00, 0x00, 0x4D,
        ],
    },
    Site {
        name: "CLOSE_UI_APP",
        rva: K_CLOSE_UI_APP_RVA,
        n: 24,
        bytes: [
            0x56, 0x57, 0x48, 0x83, 0xEC, 0x38, 0x44, 0x89, 0xC8, 0x4C, 0x8D, 0x4C, 0x24, 0x34, 0x48, 0x89,
            0xCF, 0x48, 0x8D, 0x4C, 0x24, 0x20, 0x41, 0x89,
        ],
    },
];

pub fn parse_convar_bool(raw: &str) -> i32 {
    let s = raw.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\r' | '\n'));
    if s.is_empty() {
        return -1;
    }
    let lower = s.to_ascii_lowercase();
    match lower.as_str() {
        "on" | "1" | "true" | "yes" => 1,
        "off" | "0" | "false" | "no" => 0,
        _ => -1,
    }
}

pub trait Host {
    fn game_version(&mut self) -> u32;
    fn has_base(&mut self) -> bool;
    fn same_site(&mut self, rva: u32, want: &[u8]) -> bool;
    fn log(&mut self, line: String);
    fn ini_string(&mut self, key: &str, default: &str) -> String;
    fn server_convar(&mut self, name: &str) -> String;
    fn can_hotkey(&mut self) -> bool;
    fn key_held(&mut self, vk: i32) -> bool;
    fn is_map_active(&mut self) -> Option<bool>;
    fn close_map(&mut self) -> bool;
    fn launch_map(&mut self) -> Option<(i32, bool)>;
    fn ped_valid(&mut self, ped: u64) -> bool;
    fn loading_screen(&mut self) -> bool;
    fn screen_faded_in(&mut self) -> bool;
    fn read_table_raw(&mut self) -> Option<(u32, u64)>;
    fn should_update(&mut self) -> bool;
    fn id_at(&mut self, table: u64, index: u32) -> Option<u32>;
    fn reveal_volume(&mut self, id: u32) -> bool;
}

pub fn bad_site<H: Host>(host: &mut H) -> Option<&'static str> {
    if !host.has_base() {
        return Some(SITES[0].name);
    }
    for s in SITES.iter() {
        if !host.same_site(s.rva, &s.bytes[..s.n as usize]) {
            return Some(s.name);
        }
    }
    None
}

fn read_table<H: Host>(host: &mut H, cap: &mut u32, table: &mut u64) -> bool {
    if !host.has_base() {
        return false;
    }
    let Some((c, t)) = host.read_table_raw() else {
        return false;
    };
    *cap = c;
    *table = t;
    c != 0 && c <= (1 << 22) && (c & (c - 1)) == 0 && t >= 0x10000
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct MapReveal {
    pub loaded: bool,
    pub checked: bool,
    pub build_ok: bool,
    pub ini_key: i32,
    pub ini_reveal: bool,
    pub key: i32,
    pub reveal: bool,
    pub asked_at: u64,
    pub key_broken: bool,
    pub reveal_broken: bool,
    pub hotkey_down: bool,
    pub up_since: u64,
    pub last_round: u64,
    pub table: u64,
    pub cap: u32,
    pub next: u32,
    pub ids: u32,
    pub rounds: i32,
    pub opened: i32,
}

impl MapReveal {
    pub fn new() -> Self {
        MapReveal::default()
    }

    pub fn check_build<H: Host>(&mut self, host: &mut H) {
        if self.checked {
            return;
        }
        self.checked = true;
        let version = host.game_version();
        self.build_ok = version == K_BUILD;
        if !self.build_ok {
            host.log(format!(
                "map: this game build ({}) is not 1.0.2.1: the M map and the map reveal stay off",
                version
            ));
            return;
        }
        if let Some(bad) = bad_site(host) {
            self.build_ok = false;
            host.log(format!(
                "map: {} is not what build 1.0.2.1 has there: the M map and the map reveal stay off",
                bad
            ));
        }
    }

    pub fn settings<H: Host>(&mut self, host: &mut H, now: u64) {
        let first = !self.loaded;
        if first {
            self.loaded = true;
            self.ini_key = vimp_ui::key_by_name(&host.ini_string("big_map_key", "none"));
            self.ini_reveal = host.ini_string("map_reveal", "0") == "1";
        } else if now.wrapping_sub(self.asked_at) < 1000 {
            return;
        }
        self.asked_at = now;
        let srv_key = vimp_ui::key_by_name(&host.server_convar("vimp_big_map_key"));
        let srv_reveal = parse_convar_bool(&host.server_convar("vimp_map_reveal"));
        let key = if self.ini_key != 0 { self.ini_key } else { srv_key };
        let reveal = if srv_reveal >= 0 {
            srv_reveal != 0
        } else {
            self.ini_reveal
        };
        if !first && key == self.key && reveal == self.reveal {
            return;
        }
        self.key = key;
        self.reveal = reveal;
        if key != 0 || reveal {
            self.check_build(host);
        }
        let key_text = if key == 0 {
            "off"
        } else if self.ini_key != 0 {
            "on (vimp.ini's big_map_key)"
        } else {
            "on (the server's vimp_big_map_key)"
        };
        let reveal_text = if !reveal {
            "off"
        } else if srv_reveal >= 0 {
            "on (the server's vimp_map_reveal)"
        } else {
            "on (vimp.ini's map_reveal)"
        };
        host.log(format!(
            "map: big map key {}, fog reveal {}",
            key_text, reveal_text
        ));
    }

    pub fn hotkey_step<H: Host>(&mut self, host: &mut H) {
        if self.key == 0 || self.key_broken {
            return;
        }
        let can = host.can_hotkey();
        let down = can && host.key_held(self.key);
        let pressed = down && !self.hotkey_down;
        self.hotkey_down = down;
        if !pressed {
            return;
        }
        if !host.has_base() {
            self.key_broken = true;
            host.log("map: the game's map state could not be read: the map key is off from now on".to_string());
            return;
        }
        let active = match host.is_map_active() {
            Some(a) => a,
            None => {
                self.key_broken = true;
                host.log("map: the game's map state could not be read: the map key is off from now on".to_string());
                return;
            }
        };
        if active {
            if !host.close_map() {
                self.key_broken = true;
                host.log("map: closing the map faulted: the map key is off from now on".to_string());
            }
            return;
        }
        let Some((res, has)) = host.launch_map() else {
            self.key_broken = true;
            host.log("map: opening the map faulted: the map key is off from now on".to_string());
            return;
        };
        self.opened += 1;
        if self.opened <= 3 || self.opened % 50 == 0 {
            host.log(format!(
                "map: opened (launch said {}; \"map\" {} in the UI apps; {} times so far)",
                res,
                if has { "is" } else { "is not" },
                self.opened
            ));
        }
    }

    pub fn reveal_step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if !self.reveal || self.reveal_broken {
            return;
        }
        let up = host.ped_valid(me) && !host.loading_screen() && host.screen_faded_in();
        if !up {
            self.up_since = 0;
            return;
        }
        if self.up_since == 0 {
            self.up_since = now;
        }
        if now.wrapping_sub(self.up_since) < 2000 {
            return;
        }
        if self.table == 0 {
            if self.last_round != 0 && now.wrapping_sub(self.last_round) < K_AGAIN_MS {
                return;
            }
            if !read_table(host, &mut self.cap, &mut self.table) || !host.should_update() {
                self.reveal_broken = true;
                self.table = 0;
                host.log("map: the map's volume table could not be read: the map stays as the game left it".to_string());
                return;
            }
            self.next = 0;
            self.ids = 0;
        } else {
            let mut cap = 0u32;
            let mut table = 0u64;
            if !read_table(host, &mut cap, &mut table) {
                self.table = 0;
                self.last_round = now;
                return;
            }
            if cap != self.cap || table != self.table {
                self.cap = cap;
                self.table = table;
                self.next = 0;
                self.ids = 0;
            }
        }
        let end = if self.next + K_PER_PASS < self.cap {
            self.next + K_PER_PASS
        } else {
            self.cap
        };
        while self.next < end {
            let Some(id) = host.id_at(self.table, self.next) else {
                self.reveal_broken = true;
                self.table = 0;
                host.log(format!(
                    "map: revealing faulted at entry {}: the rest of the map stays covered",
                    self.next
                ));
                return;
            };
            if id != 0 && !host.reveal_volume(id) {
                self.reveal_broken = true;
                self.table = 0;
                host.log(format!(
                    "map: revealing faulted at entry {}: the rest of the map stays covered",
                    self.next
                ));
                return;
            }
            if id != 0 {
                self.ids += 1;
            }
            self.next += 1;
        }
        if self.next >= self.cap {
            self.rounds += 1;
            if self.rounds <= 2 || self.rounds % 12 == 0 {
                host.log(format!(
                    "map: fog lifted from {} volumes (table of {}; round {}, again in {} min)",
                    self.ids,
                    self.cap,
                    self.rounds,
                    K_AGAIN_MS / 60000
                ));
            }
            self.table = 0;
            self.last_round = now;
        }
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        self.settings(host, now);
        if !self.build_ok {
            return;
        }
        self.hotkey_step(host);
        self.reveal_step(host, me, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashSet};

    struct Mock {
        version: u32,
        has_base: bool,
        bad_sites: HashSet<u32>,
        site_calls: Vec<(u32, Vec<u8>)>,
        logs: Vec<String>,
        ini: BTreeMap<String, String>,
        convars: BTreeMap<String, String>,
        server_reads: Vec<String>,
        can: bool,
        held: bool,
        can_calls: u32,
        held_calls: Vec<i32>,
        map_active: Option<bool>,
        close_ok: bool,
        close_calls: u32,
        launch: Option<(i32, bool)>,
        launch_calls: u32,
        is_map_calls: u32,
        invalid: HashSet<u64>,
        loading: bool,
        faded: bool,
        ped_calls: Vec<u64>,
        loading_calls: u32,
        faded_calls: u32,
        table_raw: Option<(u32, u64)>,
        read_table_calls: u32,
        should_ok: bool,
        update_calls: u32,
        id_fault: Option<u32>,
        ids: BTreeMap<u32, u32>,
        reveal_fail: Option<u32>,
        reveal_calls: Vec<u32>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                version: K_BUILD,
                has_base: true,
                bad_sites: HashSet::new(),
                site_calls: Vec::new(),
                logs: Vec::new(),
                ini: BTreeMap::new(),
                convars: BTreeMap::new(),
                server_reads: Vec::new(),
                can: true,
                held: false,
                can_calls: 0,
                held_calls: Vec::new(),
                map_active: Some(false),
                close_ok: true,
                close_calls: 0,
                launch: Some((0, true)),
                launch_calls: 0,
                is_map_calls: 0,
                invalid: HashSet::new(),
                loading: false,
                faded: true,
                ped_calls: Vec::new(),
                loading_calls: 0,
                faded_calls: 0,
                table_raw: Some((0, 0)),
                read_table_calls: 0,
                should_ok: true,
                update_calls: 0,
                id_fault: None,
                ids: BTreeMap::new(),
                reveal_fail: None,
                reveal_calls: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn game_version(&mut self) -> u32 {
            self.version
        }
        fn has_base(&mut self) -> bool {
            self.has_base
        }
        fn same_site(&mut self, rva: u32, want: &[u8]) -> bool {
            self.site_calls.push((rva, want.to_vec()));
            !self.bad_sites.contains(&rva)
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn ini_string(&mut self, key: &str, default: &str) -> String {
            self.ini.get(key).cloned().unwrap_or_else(|| default.to_string())
        }
        fn server_convar(&mut self, name: &str) -> String {
            self.server_reads.push(name.to_string());
            self.convars.get(name).cloned().unwrap_or_default()
        }
        fn can_hotkey(&mut self) -> bool {
            self.can_calls += 1;
            self.can
        }
        fn key_held(&mut self, vk: i32) -> bool {
            self.held_calls.push(vk);
            self.held
        }
        fn is_map_active(&mut self) -> Option<bool> {
            self.is_map_calls += 1;
            self.map_active
        }
        fn close_map(&mut self) -> bool {
            self.close_calls += 1;
            self.close_ok
        }
        fn launch_map(&mut self) -> Option<(i32, bool)> {
            self.launch_calls += 1;
            self.launch
        }
        fn ped_valid(&mut self, ped: u64) -> bool {
            self.ped_calls.push(ped);
            !self.invalid.contains(&ped)
        }
        fn loading_screen(&mut self) -> bool {
            self.loading_calls += 1;
            self.loading
        }
        fn screen_faded_in(&mut self) -> bool {
            self.faded_calls += 1;
            self.faded
        }
        fn read_table_raw(&mut self) -> Option<(u32, u64)> {
            self.read_table_calls += 1;
            self.table_raw
        }
        fn should_update(&mut self) -> bool {
            self.update_calls += 1;
            self.should_ok
        }
        fn id_at(&mut self, _table: u64, index: u32) -> Option<u32> {
            if self.id_fault == Some(index) {
                None
            } else {
                Some(self.ids.get(&index).copied().unwrap_or(0))
            }
        }
        fn reveal_volume(&mut self, id: u32) -> bool {
            self.reveal_calls.push(id);
            self.reveal_fail != Some(id)
        }
    }

    #[test]
    fn sites_match_the_documented_build_bytes_and_bad_site_names_first_mismatch() {
        let expected: [(&str, u32, &[u8]); 5] = [
            (
                "UI_APP_INIT",
                K_UI_APP_INIT_RVA,
                &[0xE9, 0x1B, 0, 0, 0, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC],
            ),
            (
                "IS_MAP_ACTIVE",
                K_IS_MAP_ACTIVE_RVA,
                &[
                    0x48, 0x83, 0xEC, 0x28, 0xE8, 0xB7, 0, 0, 0, 0xE8, 0xC2, 0, 0, 0, 0x0F, 0xB7, 0x50, 0x28, 0x48,
                    0x8B, 0x48, 0x20, 0x41, 0xB8,
                ],
            ),
            (
                "UI_APP_PARAMS_INIT",
                K_PARAMS_INIT_RVA,
                &[
                    0x48, 0x89, 0xC8, 0xC5, 0xF8, 0x57, 0xC0, 0x48, 0xC7, 0x41, 0x10, 0, 0, 0, 0, 0xC5, 0xF8, 0x11,
                    0x01, 0x89, 0x51, 0x18, 0xC3,
                ],
            ),
            (
                "LAUNCH_UI_APP",
                K_LAUNCH_UI_APP_RVA,
                &[
                    0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x70, 0x89, 0xD0, 0x8A, 0x94, 0x24, 0xB0, 0, 0, 0, 0x8A,
                    0x9C, 0x24, 0xB8, 0, 0, 0, 0x4D,
                ],
            ),
            (
                "CLOSE_UI_APP",
                K_CLOSE_UI_APP_RVA,
                &[
                    0x56, 0x57, 0x48, 0x83, 0xEC, 0x38, 0x44, 0x89, 0xC8, 0x4C, 0x8D, 0x4C, 0x24, 0x34, 0x48, 0x89,
                    0xCF, 0x48, 0x8D, 0x4C, 0x24, 0x20, 0x41, 0x89,
                ],
            ),
        ];
        assert_eq!(SITES.len(), expected.len());
        for (i, (name, rva, bytes)) in expected.iter().enumerate() {
            assert_eq!(SITES[i].name, *name);
            assert_eq!(SITES[i].rva, *rva);
            assert_eq!(SITES[i].n as usize, bytes.len());
            assert_eq!(&SITES[i].bytes[..SITES[i].n as usize], *bytes);
        }

        let mut h = Mock::new();
        assert_eq!(bad_site(&mut h), None);
        assert_eq!(h.site_calls.len(), 5);
        for (i, (_, rva, bytes)) in expected.iter().enumerate() {
            assert_eq!(h.site_calls[i].0, *rva);
            assert_eq!(h.site_calls[i].1, bytes.to_vec());
        }

        let mut h = Mock::new();
        h.bad_sites.insert(K_PARAMS_INIT_RVA);
        assert_eq!(bad_site(&mut h), Some("UI_APP_PARAMS_INIT"));
        assert_eq!(h.site_calls.len(), 3);

        let mut h = Mock::new();
        h.has_base = false;
        assert_eq!(bad_site(&mut h), Some("UI_APP_INIT"));
        assert!(h.site_calls.is_empty());
    }

    #[test]
    fn parse_convar_bool_matches_server_words() {
        for s in ["on", "1", "true", "yes", " ON ", "\tYes\r\n"] {
            assert_eq!(parse_convar_bool(s), 1, "{s}");
        }
        for s in ["off", "0", "false", "no", " OFF ", "\tno\r\n"] {
            assert_eq!(parse_convar_bool(s), 0, "{s}");
        }
        for s in ["", "   ", "\t\r\n", "2", "o n", "maybe", "true1"] {
            assert_eq!(parse_convar_bool(s), -1, "{s}");
        }
    }

    #[test]
    fn check_build_version_and_site_mismatch_latch_once() {
        let mut h = Mock::new();
        h.version = 1234;
        let mut c = MapReveal::new();
        c.check_build(&mut h);
        assert!(c.checked);
        assert!(!c.build_ok);
        assert_eq!(
            h.logs,
            vec!["map: this game build (1234) is not 1.0.2.1: the M map and the map reveal stay off".to_string()]
        );
        h.version = K_BUILD;
        h.logs.clear();
        c.check_build(&mut h);
        assert!(h.logs.is_empty());
        assert!(h.site_calls.is_empty());

        let mut h = Mock::new();
        h.bad_sites.insert(K_CLOSE_UI_APP_RVA);
        let mut c = MapReveal::new();
        c.check_build(&mut h);
        assert!(c.checked);
        assert!(!c.build_ok);
        assert_eq!(
            h.logs,
            vec!["map: CLOSE_UI_APP is not what build 1.0.2.1 has there: the M map and the map reveal stay off".to_string()]
        );
        h.logs.clear();
        c.check_build(&mut h);
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        let mut c = MapReveal::new();
        c.check_build(&mut h);
        assert!(c.checked);
        assert!(c.build_ok);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn settings_first_load_server_overrides_refresh_cadence_and_logs_sources() {
        let mut h = Mock::new();
        h.ini.insert("big_map_key".into(), "m".into());
        h.ini.insert("map_reveal".into(), "1".into());
        h.convars.insert("vimp_big_map_key".into(), "k".into());
        h.convars.insert("vimp_map_reveal".into(), "0".into());
        let mut c = MapReveal::new();
        c.settings(&mut h, 1000);
        assert!(c.loaded);
        assert_eq!(c.ini_key, 'M' as i32);
        assert!(c.ini_reveal);
        assert_eq!(c.key, 'M' as i32);
        assert!(!c.reveal);
        assert_eq!(c.asked_at, 1000);
        assert!(c.checked);
        assert!(c.build_ok);
        assert_eq!(h.server_reads, vec!["vimp_big_map_key", "vimp_map_reveal"]);
        assert_eq!(
            h.logs,
            vec!["map: big map key on (vimp.ini's big_map_key), fog reveal off".to_string()]
        );

        h.logs.clear();
        c.settings(&mut h, 1500);
        assert_eq!(h.server_reads.len(), 2);
        assert!(h.logs.is_empty());

        h.convars.insert("vimp_map_reveal".into(), "on".into());
        c.settings(&mut h, 2000);
        assert!(c.reveal);
        assert_eq!(h.server_reads.len(), 4);
        assert_eq!(
            h.logs,
            vec!["map: big map key on (vimp.ini's big_map_key), fog reveal on (the server's vimp_map_reveal)".to_string()]
        );

        h.logs.clear();
        h.convars.insert("vimp_map_reveal".into(), "off".into());
        c.settings(&mut h, 3000);
        assert!(!c.reveal);
        assert_eq!(
            h.logs,
            vec!["map: big map key on (vimp.ini's big_map_key), fog reveal off".to_string()]
        );

        h.logs.clear();
        h.convars.insert("vimp_map_reveal".into(), String::new());
        c.settings(&mut h, 4000);
        assert!(c.reveal);
        assert_eq!(
            h.logs,
            vec!["map: big map key on (vimp.ini's big_map_key), fog reveal on (vimp.ini's map_reveal)".to_string()]
        );

        h.logs.clear();
        h.convars.insert("vimp_map_reveal".into(), "true".into());
        c.settings(&mut h, 5000);
        assert_eq!(h.server_reads.len(), 10);
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        h.ini.insert("big_map_key".into(), "none".into());
        h.ini.insert("map_reveal".into(), "0".into());
        h.convars.insert("vimp_big_map_key".into(), "F3".into());
        h.convars.insert("vimp_map_reveal".into(), "Yes".into());
        let mut c = MapReveal::new();
        c.settings(&mut h, 500);
        assert_eq!(c.key, 0x72);
        assert!(c.reveal);
        assert!(c.checked);
        assert!(c.build_ok);
        assert_eq!(
            h.logs,
            vec!["map: big map key on (the server's vimp_big_map_key), fog reveal on (the server's vimp_map_reveal)".to_string()]
        );

        let mut h = Mock::new();
        h.ini.insert("big_map_key".into(), "none".into());
        h.ini.insert("map_reveal".into(), "0".into());
        let mut c = MapReveal::new();
        c.settings(&mut h, 500);
        assert_eq!(c.key, 0);
        assert!(!c.reveal);
        assert!(!c.checked);
        assert_eq!(h.logs, vec!["map: big map key off, fog reveal off".to_string()]);
        h.logs.clear();
        h.convars.insert("vimp_big_map_key".into(), "25".into());
        c.settings(&mut h, 1500);
        assert_eq!(c.key, 25);
        assert!(c.checked);
        assert!(c.build_ok);
        assert_eq!(
            h.logs,
            vec!["map: big map key on (the server's vimp_big_map_key), fog reveal off".to_string()]
        );
    }

    #[test]
    fn hotkey_opens_closes_uses_edge_and_resets_when_gated() {
        let mut h = Mock::new();
        let mut c = MapReveal::new();
        c.hotkey_step(&mut h);
        assert_eq!(h.can_calls, 0);

        c.key = 77;
        c.key_broken = true;
        c.hotkey_step(&mut h);
        assert_eq!(h.can_calls, 0);

        let mut c = MapReveal::new();
        c.key = 77;
        h.can = false;
        h.held = true;
        c.hotkey_step(&mut h);
        assert_eq!(h.can_calls, 1);
        assert!(h.held_calls.is_empty());
        assert!(!c.hotkey_down);
        assert_eq!(h.is_map_calls, 0);

        h.can = true;
        h.held = false;
        c.hotkey_step(&mut h);
        assert_eq!(h.held_calls, vec![77]);
        assert!(!c.hotkey_down);
        h.held = true;
        h.map_active = Some(true);
        c.hotkey_step(&mut h);
        assert!(c.hotkey_down);
        assert_eq!(h.is_map_calls, 1);
        assert_eq!(h.close_calls, 1);
        assert_eq!(h.launch_calls, 0);
        assert!(h.logs.is_empty());

        c.hotkey_step(&mut h);
        assert_eq!(h.is_map_calls, 1);
        h.held = false;
        c.hotkey_step(&mut h);
        assert!(!c.hotkey_down);
        assert_eq!(h.is_map_calls, 1);

        h.held = true;
        h.map_active = Some(false);
        h.launch = Some((0, true));
        c.hotkey_step(&mut h);
        assert_eq!(c.opened, 1);
        assert_eq!(h.launch_calls, 1);
        assert_eq!(
            h.logs,
            vec!["map: opened (launch said 0; \"map\" is in the UI apps; 1 times so far)".to_string()]
        );

        h.launch = Some((7, false));
        for expected in 2..=50 {
            h.held = false;
            c.hotkey_step(&mut h);
            h.held = true;
            c.hotkey_step(&mut h);
            assert_eq!(c.opened, expected);
            if expected <= 3 || expected == 50 {
                let text = format!(
                    "map: opened (launch said 7; \"map\" is not in the UI apps; {} times so far)",
                    expected
                );
                assert_eq!(h.logs.last().unwrap(), &text);
            }
        }
        assert_eq!(c.opened, 50);
        assert_eq!(h.logs.len(), 4);

        h.can = false;
        h.held = true;
        c.hotkey_step(&mut h);
        assert!(!c.hotkey_down);
        h.can = true;
        h.map_active = Some(true);
        c.hotkey_step(&mut h);
        assert_eq!(h.is_map_calls, 52);
        assert_eq!(h.close_calls, 2);
    }

    #[test]
    fn hotkey_faults_latch_the_key_off_with_exact_logs() {
        let mut h = Mock::new();
        let mut c = MapReveal::new();
        c.key = 77;
        h.map_active = None;
        h.held = true;
        c.hotkey_step(&mut h);
        assert!(c.key_broken);
        assert_eq!(
            h.logs,
            vec!["map: the game's map state could not be read: the map key is off from now on".to_string()]
        );
        let calls = h.is_map_calls;
        h.held = false;
        c.hotkey_step(&mut h);
        h.held = true;
        c.hotkey_step(&mut h);
        assert_eq!(h.is_map_calls, calls);

        let mut h = Mock::new();
        h.has_base = false;
        let mut c = MapReveal::new();
        c.key = 77;
        h.held = true;
        c.hotkey_step(&mut h);
        assert!(c.key_broken);
        assert_eq!(h.is_map_calls, 0);
        assert_eq!(
            h.logs,
            vec!["map: the game's map state could not be read: the map key is off from now on".to_string()]
        );

        let mut h = Mock::new();
        h.map_active = Some(true);
        h.close_ok = false;
        let mut c = MapReveal::new();
        c.key = 77;
        h.held = true;
        c.hotkey_step(&mut h);
        assert!(c.key_broken);
        assert_eq!(
            h.logs,
            vec!["map: closing the map faulted: the map key is off from now on".to_string()]
        );

        let mut h = Mock::new();
        h.map_active = Some(false);
        h.launch = None;
        let mut c = MapReveal::new();
        c.key = 77;
        h.held = true;
        c.hotkey_step(&mut h);
        assert!(c.key_broken);
        assert_eq!(c.opened, 0);
        assert_eq!(
            h.logs,
            vec!["map: opening the map faulted: the map key is off from now on".to_string()]
        );
    }

    fn set_up_ready(c: &mut MapReveal, h: &mut Mock) {
        h.held = false;
        c.reveal_step(h, 42, 1000);
        assert_eq!(c.up_since, 1000);
        assert_eq!(h.read_table_calls, 0);
    }

    #[test]
    fn reveal_gates_up_waits_two_seconds_and_reports_rounds() {
        let mut h = Mock::new();
        let mut c = MapReveal::new();
        c.reveal_step(&mut h, 42, 1000);
        assert_eq!(c.up_since, 0);
        assert_eq!(h.read_table_calls, 0);

        c.reveal = true;
        h.invalid.insert(42);
        c.reveal_step(&mut h, 42, 2000);
        assert_eq!(c.up_since, 0);
        h.invalid.clear();
        h.loading = true;
        c.reveal_step(&mut h, 42, 2000);
        assert_eq!(c.up_since, 0);
        h.loading = false;
        h.faded = false;
        c.reveal_step(&mut h, 42, 2000);
        assert_eq!(c.up_since, 0);
        h.faded = true;
        c.reveal_step(&mut h, 42, 2000);
        assert_eq!(c.up_since, 2000);
        c.reveal_step(&mut h, 42, 3999);
        assert_eq!(h.read_table_calls, 0);

        h.table_raw = Some((4, 0x10000));
        h.ids.insert(0, 0xAA);
        h.ids.insert(1, 0);
        h.ids.insert(2, 0xBB);
        h.ids.insert(3, 0xCC);
        c.reveal_step(&mut h, 42, 4000);
        assert_eq!(c.rounds, 1);
        assert_eq!(c.ids, 3);
        assert_eq!(c.next, 4);
        assert_eq!(c.cap, 4);
        assert_eq!(c.table, 0);
        assert_eq!(c.last_round, 4000);
        assert_eq!(h.reveal_calls, vec![0xAA, 0xBB, 0xCC]);
        assert_eq!(h.update_calls, 1);
        assert_eq!(
            h.logs,
            vec!["map: fog lifted from 3 volumes (table of 4; round 1, again in 5 min)".to_string()]
        );

        h.logs.clear();
        c.reveal_step(&mut h, 42, 4001);
        assert_eq!(h.read_table_calls, 1);
        assert!(h.logs.is_empty());

        let mut now = 4000u64;
        for round in 2..=12 {
            now += K_AGAIN_MS;
            let before = h.logs.len();
            c.reveal_step(&mut h, 42, now);
            assert_eq!(c.rounds, round);
            if round == 2 || round == 12 {
                assert_eq!(h.logs.len(), before + 1);
                assert_eq!(
                    h.logs.last().unwrap(),
                    &format!(
                        "map: fog lifted from 3 volumes (table of 4; round {}, again in 5 min)",
                        round
                    )
                );
            } else {
                assert_eq!(h.logs.len(), before);
            }
            assert_eq!(c.last_round, now);
        }
        assert_eq!(h.logs.len(), 2);

        c.up_since = 5000;
        h.invalid.insert(42);
        c.reveal_step(&mut h, 42, 12_000);
        assert_eq!(c.up_since, 0);
        h.invalid.clear();
        c.reveal_step(&mut h, 42, 13_000);
        assert_eq!(c.up_since, 13_000);
        let reads = h.read_table_calls;
        c.reveal_step(&mut h, 42, 14_999);
        assert_eq!(h.read_table_calls, reads);
        h.table_raw = Some((4, 0x10000));
        c.reveal_step(&mut h, 42, 15_000);
        assert_eq!(h.read_table_calls, reads + 1);
    }

    #[test]
    fn reveal_chunks_five_twelve_tracks_table_changes_and_resets_ids() {
        let mut h = Mock::new();
        let mut c = MapReveal::new();
        c.reveal = true;
        set_up_ready(&mut c, &mut h);
        h.table_raw = Some((1024, 0x20000));
        h.ids.insert(0, 1);
        h.ids.insert(511, 2);
        h.ids.insert(512, 3);
        h.ids.insert(1023, 4);
        c.reveal_step(&mut h, 42, 3000);
        assert_eq!(c.next, 512);
        assert_eq!(c.ids, 2);
        assert_eq!(c.table, 0x20000);
        assert_eq!(h.reveal_calls, vec![1, 2]);
        assert_eq!(c.rounds, 0);

        c.reveal_step(&mut h, 42, 3100);
        assert_eq!(c.next, 1024);
        assert_eq!(c.ids, 4);
        assert_eq!(c.table, 0);
        assert_eq!(c.rounds, 1);
        assert_eq!(h.reveal_calls, vec![1, 2, 3, 4]);
        assert_eq!(
            h.logs,
            vec!["map: fog lifted from 4 volumes (table of 1024; round 1, again in 5 min)".to_string()]
        );

        let mut h = Mock::new();
        let mut c = MapReveal::new();
        c.reveal = true;
        set_up_ready(&mut c, &mut h);
        h.table_raw = Some((1024, 0x20000));
        h.ids.insert(0, 1);
        c.reveal_step(&mut h, 42, 3000);
        assert_eq!(c.next, 512);
        assert_eq!(c.ids, 1);
        h.table_raw = Some((2048, 0x20000));
        c.reveal_step(&mut h, 42, 3100);
        assert_eq!(c.cap, 2048);
        assert_eq!(c.table, 0x20000);
        assert_eq!(c.next, 512);
        assert_eq!(c.ids, 1);
        assert_eq!(h.reveal_calls, vec![1, 1]);

        h.table_raw = Some((2048, 0x30000));
        c.reveal_step(&mut h, 42, 3200);
        assert_eq!(c.table, 0x30000);
        assert_eq!(c.next, 512);
        assert_eq!(c.ids, 1);
        assert_eq!(h.reveal_calls, vec![1, 1, 1]);

        h.table_raw = None;
        c.reveal_step(&mut h, 42, 3300);
        assert_eq!(c.table, 0);
        assert_eq!(c.last_round, 3300);
        assert!(!c.reveal_broken);
        let reads = h.read_table_calls;
        c.reveal_step(&mut h, 42, 3400);
        assert_eq!(h.read_table_calls, reads);
        assert_eq!(c.rounds, 0);
    }

    #[test]
    fn reveal_initial_table_invalid_or_update_fault_breaks() {
        let cases: [(Option<(u32, u64)>, u32); 6] = [
            (Some((0, 0x10000)), 0),
            (Some(((1 << 22) + 1, 0x10000)), (1 << 22) + 1),
            (Some((3, 0x10000)), 3),
            (Some((4, 0xFFFF)), 4),
            (None, 0),
            (Some((4, 0)), 4),
        ];
        for (raw, cap_after) in cases {
            let mut h = Mock::new();
            h.table_raw = raw;
            if raw.is_none() {
                h.has_base = false;
            }
            let mut c = MapReveal::new();
            c.reveal = true;
            h.ped_calls.clear();
            if h.has_base {
                h.invalid.clear();
                c.reveal_step(&mut h, 42, 500);
                assert_eq!(c.up_since, 500);
            } else {
                let mut h2 = Mock::new();
                h2.table_raw = None;
                h2.ids.clear();
                c.reveal_step(&mut h2, 42, 500);
                assert_eq!(c.up_since, 500);
                h2.has_base = false;
                c.reveal_step(&mut h2, 42, 2500);
                assert!(c.reveal_broken);
                assert_eq!(c.table, 0);
                assert_eq!(h2.read_table_calls, 0);
                assert_eq!(
                    h2.logs,
                    vec!["map: the map's volume table could not be read: the map stays as the game left it".to_string()]
                );
                continue;
            }
            c.reveal_step(&mut h, 42, 2500);
            assert!(c.reveal_broken, "raw {:?}", raw);
            assert_eq!(c.table, 0);
            assert_eq!(c.cap, cap_after);
            assert_eq!(h.reveal_calls.len(), 0);
            assert_eq!(
                h.logs,
                vec!["map: the map's volume table could not be read: the map stays as the game left it".to_string()]
            );
            let reads = h.read_table_calls;
            c.reveal_step(&mut h, 42, 9000);
            assert_eq!(h.read_table_calls, reads);
        }

        let mut h = Mock::new();
        let mut c = MapReveal::new();
        c.reveal = true;
        set_up_ready(&mut c, &mut h);
        h.table_raw = Some((4, 0x10000));
        h.should_ok = false;
        c.reveal_step(&mut h, 42, 3000);
        assert!(c.reveal_broken);
        assert_eq!(c.table, 0);
        assert_eq!(c.cap, 4);
        assert_eq!(h.update_calls, 1);
        assert_eq!(
            h.logs,
            vec!["map: the map's volume table could not be read: the map stays as the game left it".to_string()]
        );
    }

    #[test]
    fn reveal_entry_faults_break_at_the_entry_and_keep_prior_progress() {
        let mut h = Mock::new();
        let mut c = MapReveal::new();
        c.reveal = true;
        set_up_ready(&mut c, &mut h);
        h.table_raw = Some((1024, 0x20000));
        h.ids.insert(0, 1);
        h.ids.insert(512, 3);
        h.ids.insert(513, 4);
        c.reveal_step(&mut h, 42, 3000);
        assert_eq!(c.next, 512);
        assert_eq!(c.ids, 1);
        h.ids.insert(512, 3);
        h.id_fault = Some(513);
        c.reveal_step(&mut h, 42, 3100);
        assert!(c.reveal_broken);
        assert_eq!(c.table, 0);
        assert_eq!(c.next, 513);
        assert_eq!(c.ids, 2);
        assert_eq!(
            h.logs,
            vec![
                "map: revealing faulted at entry 513: the rest of the map stays covered".to_string()
            ]
        );
        let reads = h.read_table_calls;
        c.reveal_step(&mut h, 42, 9000);
        assert_eq!(h.read_table_calls, reads);

        let mut h = Mock::new();
        let mut c = MapReveal::new();
        c.reveal = true;
        set_up_ready(&mut c, &mut h);
        h.table_raw = Some((1024, 0x20000));
        h.ids.insert(0, 1);
        c.reveal_step(&mut h, 42, 3000);
        h.ids.insert(512, 9);
        h.reveal_fail = Some(9);
        c.reveal_step(&mut h, 42, 3100);
        assert!(c.reveal_broken);
        assert_eq!(c.table, 0);
        assert_eq!(c.next, 512);
        assert_eq!(c.ids, 1);
        assert_eq!(
            h.logs,
            vec!["map: revealing faulted at entry 512: the rest of the map stays covered".to_string()]
        );
        assert_eq!(h.reveal_calls, vec![1, 9]);
    }

    #[test]
    fn step_orders_settings_then_build_gate_then_hotkey_and_reveal() {
        let mut h = Mock::new();
        h.ini.insert("big_map_key".into(), "none".into());
        h.ini.insert("map_reveal".into(), "0".into());
        h.convars.insert("vimp_big_map_key".into(), "M".into());
        h.convars.insert("vimp_map_reveal".into(), "on".into());
        let mut c = MapReveal::new();
        c.step(&mut h, 42, 1000);
        assert_eq!(c.key, 'M' as i32);
        assert!(c.reveal);
        assert!(c.build_ok);
        assert_eq!(c.up_since, 1000);
        assert_eq!(h.can_calls, 1);
        assert_eq!(h.ped_calls, vec![42]);
        assert_eq!(h.site_calls.len(), 5);
        assert_eq!(c.asked_at, 1000);
        assert_eq!(
            h.logs,
            vec!["map: big map key on (the server's vimp_big_map_key), fog reveal on (the server's vimp_map_reveal)".to_string()]
        );

        let mut h = Mock::new();
        h.version = 999;
        h.ini.insert("big_map_key".into(), "M".into());
        let mut c = MapReveal::new();
        c.step(&mut h, 42, 1000);
        assert!(!c.build_ok);
        assert_eq!(c.up_since, 0);
        assert_eq!(h.can_calls, 0);
        assert!(h.ped_calls.is_empty());
        assert_eq!(
            h.logs,
            vec![
                "map: this game build (999) is not 1.0.2.1: the M map and the map reveal stay off".to_string(),
                "map: big map key on (vimp.ini's big_map_key), fog reveal off".to_string(),
            ]
        );
    }
}
