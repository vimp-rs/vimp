use std::collections::{BTreeMap, BTreeSet};

pub const K_RESET_ITER: u64 = 0x2327_97B2_C6C7_D147;
pub const K_NEXT_ITER: u64 = 0x817C_8283_C31C_04E9;
pub const K_HASH_OF: u64 = 0xCA4D_7C2F_8DB3_4762;
pub const K_TERMINATE: u64 = 0xBF15_E5AD_7812_AD51;
pub const K_THIS_THREAD: u64 = 0x9410_969F_AAAD_A3CB;
pub const K_MAX_THREADS: i32 = 1024;
pub const K_SUN: i32 = 0x00FF_D166;
pub const K_LOG_NAME: &str = "vimp.log";

pub const K_GUESSES: &[&str] = &[
    "main",
    "main_persistent",
    "startup",
    "standard_global_init",
    "standard_global_reg",
    "initial",
    "ingamehud",
    "cellphone_controller",
    "cellphone_flashhand",
    "dialler",
    "phone",
    "phone_controller",
    "phone_main",
    "smartphone",
    "appcontacts",
    "appinternet",
    "appcamera",
    "appmedia",
    "appemail",
    "apptextmessage",
    "appsettings",
    "apptrackify",
    "appmpemail",
    "appjipmp",
    "social_controller",
    "selector",
    "player_controller",
    "player_timetable_scene",
    "flow_controller",
    "mission_triggerer_a",
    "mission_triggerer_b",
    "mission_triggerer_c",
    "mission_triggerer_d",
    "mission_stat_watcher",
    "randomchar_controller",
    "ambient_controller",
    "ambient_tonya",
    "blip_controller",
    "respawn_controller",
    "save_anywhere",
    "savegame_bed",
    "shop_controller",
    "stats_controller",
    "taxiservice",
    "vehicle_gen_controller",
    "family_scene_m",
    "event_controller",
    "comms_controller",
    "context_controller",
    "code_controller",
    "building_controller",
    "cheat_controller",
    "achievement_controller",
    "pickup_controller",
    "restrictedareas",
    "replay_controller",
    "dialogue_handler",
    "emergencycalllauncher",
    "emergencycall",
    "freemode",
    "am_mp_property_int",
    "net_main",
    "prologue1",
    "jason",
    "lucia",
];

pub fn joaat(s: &str) -> u32 {
    let mut h = 0u32;
    for &raw in s.as_bytes() {
        let c = if raw >= b'A' && raw <= b'Z' { raw + 32 } else { raw };
        h = h.wrapping_add(u32::from(c));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h = h.wrapping_add(h << 15);
    h
}

pub fn guess(h: u32) -> Option<&'static str> {
    let mut names: BTreeMap<u32, &'static str> = BTreeMap::new();
    for &name in K_GUESSES {
        names.insert(joaat(name), name);
    }
    names.get(&h).copied()
}

pub fn label(h: u32) -> String {
    match guess(h) {
        Some(n) => format!("0x{:08X} ({}?)", h, n),
        None => format!("0x{:08X}", h),
    }
}

pub trait Host {
    fn native_reset_iter(&mut self) -> bool;
    fn native_next_thread(&mut self) -> Option<i32>;
    fn native_hash_of(&mut self, id: i32) -> Option<u32>;
    fn native_terminate(&mut self, id: i32) -> bool;
    fn native_this_thread(&mut self) -> Option<i32>;
    fn log(&mut self, line: String);
    fn chat_note(&mut self, tag: &str, message: &str, color: i32);
    fn env_var(&mut self, name: &str) -> Option<String>;
    fn ini_string(&mut self, key: &str, default: &str) -> String;
    fn log_name(&mut self) -> String;
    fn ped_valid(&mut self) -> bool;
    fn loading_screen_active(&mut self) -> bool;
    fn screen_faded_in(&mut self) -> bool;
}

#[derive(Debug)]
pub struct GameScripts {
    started: bool,
    seen: BTreeSet<u32>,
    kill: BTreeSet<u32>,
    ended: BTreeMap<u32, i32>,
    up_since: u64,
    last_list: u64,
    last_kill: u64,
    self_thread: i32,
    broken: bool,
    ask_list: bool,
}

impl Default for GameScripts {
    fn default() -> Self {
        GameScripts {
            started: false,
            seen: BTreeSet::new(),
            kill: BTreeSet::new(),
            ended: BTreeMap::new(),
            up_since: 0,
            last_list: 0,
            last_kill: 0,
            self_thread: -1,
            broken: false,
            ask_list: false,
        }
    }
}

fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\x0B' | b'\x0C' | b'\r')
}

fn digit_value(b: u8) -> Option<u32> {
    match b {
        b'0'..=b'9' => Some(u32::from(b - b'0')),
        b'a'..=b'f' => Some(u32::from(b - b'a') + 10),
        b'A'..=b'F' => Some(u32::from(b - b'A') + 10),
        _ => None,
    }
}

fn strtoull_base0(bytes: &[u8]) -> (u64, usize) {
    let mut i = 0usize;
    while i < bytes.len() && is_space(bytes[i]) {
        i += 1;
    }
    let mut negative = false;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        negative = bytes[i] == b'-';
        i += 1;
    }
    let mut base = 10u32;
    if i < bytes.len() && bytes[i] == b'0' {
        if i + 1 < bytes.len() && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X') {
            if i + 2 < bytes.len() && digit_value(bytes[i + 2]).is_some() {
                base = 16;
                i += 2;
            } else {
                base = 8;
            }
        } else {
            base = 8;
        }
    }
    let digits_start = i;
    let mut value = 0u64;
    let mut overflow = false;
    while i < bytes.len() {
        let Some(d) = digit_value(bytes[i]) else { break };
        if d >= base {
            break;
        }
        if !overflow {
            match value
                .checked_mul(u64::from(base))
                .and_then(|v| v.checked_add(u64::from(d)))
            {
                Some(v) => value = v,
                None => {
                    overflow = true;
                    value = u64::MAX;
                }
            }
        }
        i += 1;
    }
    if i == digits_start {
        return (0, 0);
    }
    if negative && !overflow {
        value = 0u64.wrapping_sub(value);
    }
    (value, i)
}

impl GameScripts {
    pub fn new() -> Self {
        GameScripts {
            self_thread: -1,
            ..GameScripts::default()
        }
    }

    pub fn started(&self) -> bool {
        self.started
    }

    pub fn seen(&self) -> &BTreeSet<u32> {
        &self.seen
    }

    pub fn kill(&self) -> &BTreeSet<u32> {
        &self.kill
    }

    pub fn ended(&self) -> &BTreeMap<u32, i32> {
        &self.ended
    }

    pub fn up_since(&self) -> u64 {
        self.up_since
    }

    pub fn last_list(&self) -> u64 {
        self.last_list
    }

    pub fn last_kill(&self) -> u64 {
        self.last_kill
    }

    pub fn self_thread(&self) -> i32 {
        self.self_thread
    }

    pub fn broken(&self) -> bool {
        self.broken
    }

    pub fn ask_list(&self) -> bool {
        self.ask_list
    }

    pub fn add_kills(&mut self, list: &str) {
        let bytes = list.as_bytes();
        let mut at = 0usize;
        while at < list.len() {
            let mut end = list.len();
            for (offset, &b) in bytes[at..].iter().enumerate() {
                if b == b',' || b == b' ' || b == b';' {
                    end = at + offset;
                    break;
                }
            }
            let one = &list[at..end];
            if !one.is_empty() {
                let one_bytes = one.as_bytes();
                let (v, consumed) = strtoull_base0(one_bytes);
                if consumed == one_bytes.len() {
                    if v != 0 && v <= 0xFFFF_FFFF {
                        self.kill.insert(v as u32);
                    }
                } else {
                    self.kill.insert(joaat(one));
                }
            }
            if end == list.len() {
                break;
            }
            at = end + 1;
        }
    }

    pub fn command<H: Host + ?Sized>(&mut self, host: &mut H, line: &str) -> bool {
        let l = if let Some(rest) = line.strip_prefix('/') {
            rest
        } else {
            line
        };
        if l == "scripts" {
            self.ask_list = true;
            return true;
        }
        if let Some(rest) = l.strip_prefix("scripts kill ") {
            let before = self.kill.len();
            self.add_kills(rest);
            let msg = if self.kill.len() > before {
                "ending it now and whenever it comes back"
            } else {
                "not a hash or a name"
            };
            host.chat_note("scripts", msg, K_SUN);
            self.last_kill = 0;
            return true;
        }
        false
    }

    pub fn walk<H: Host + ?Sized>(&mut self, host: &mut H) -> Result<Vec<(i32, u32)>, ()> {
        let mut out = Vec::new();
        if !host.native_reset_iter() {
            return Err(());
        }
        for _ in 0..K_MAX_THREADS {
            let id = host.native_next_thread().ok_or(())?;
            if id == 0 {
                break;
            }
            let h = host.native_hash_of(id).ok_or(())?;
            out.push((id, h));
        }
        Ok(out)
    }

    pub fn terminate<H: Host + ?Sized>(&mut self, host: &mut H, id: i32) -> bool {
        host.native_terminate(id)
    }

    pub fn this_thread<H: Host + ?Sized>(&mut self, host: &mut H) -> i32 {
        host.native_this_thread().unwrap_or(-1)
    }

    pub fn list<H: Host + ?Sized>(&mut self, host: &mut H, to_chat: bool) {
        let all = match self.walk(host) {
            Ok(all) => all,
            Err(()) => {
                self.broken = true;
                host.log("game scripts: walking the threads failed (guarded); not tried again".to_string());
                return;
            }
        };
        let mut fresh = 0i32;
        for &(id, h) in &all {
            let is_new = self.seen.insert(h);
            if is_new {
                fresh += 1;
            }
            if is_new || to_chat {
                let ours = if id == self.self_thread { " [ours]" } else { "" };
                host.log(format!("game scripts: thread {} {}{}", id, label(h), ours));
            }
            if to_chat {
                let ours = if id == self.self_thread { "  ours" } else { "" };
                host.chat_note(
                    "scripts",
                    &format!("{}  {}{}", id, label(h), ours),
                    K_SUN,
                );
            }
        }
        host.log(format!(
            "game scripts: {} running, {} not seen before",
            all.len(),
            fresh
        ));
        if to_chat {
            let log_name = host.log_name();
            host.chat_note(
                "scripts",
                &format!("{} running (list in {})", all.len(), log_name),
                K_SUN,
            );
        }
    }

    pub fn kill_step<H: Host + ?Sized>(&mut self, host: &mut H) {
        let all = match self.walk(host) {
            Ok(all) => all,
            Err(()) => {
                self.broken = true;
                host.log("game scripts: walking the threads failed (guarded); not tried again".to_string());
                return;
            }
        };
        for &(id, h) in &all {
            if id == self.self_thread || !self.kill.contains(&h) {
                continue;
            }
            let ok = self.terminate(host, id);
            let n = {
                let entry = self.ended.entry(h).or_insert(0);
                *entry = entry.wrapping_add(1);
                *entry
            };
            if !ok {
                self.broken = true;
                host.log(format!(
                    "game scripts: TERMINATE_THREAD {} {} failed (guarded); not tried again",
                    id,
                    label(h)
                ));
                return;
            }
            if n <= 3 || n % 50 == 0 {
                host.log(format!(
                    "game scripts: ended thread {} {} ({} times)",
                    id,
                    label(h),
                    n
                ));
            }
        }
    }

    pub fn step<H: Host + ?Sized>(&mut self, host: &mut H, now: u64) {
        if !self.started {
            self.started = true;
            let ini = host.ini_string("kill_scripts", "");
            self.add_kills(&ini);
            if let Some(e) = host.env_var("VIMP_KILL_SCRIPTS") {
                self.add_kills(&e);
            }
            self.self_thread = self.this_thread(host);
            host.log(format!(
                "game scripts: our thread {}; ending {} script(s) when they run",
                self.self_thread,
                self.kill.len()
            ));
        }
        if self.broken {
            return;
        }
        let up = host.ped_valid()
            && !host.loading_screen_active()
            && host.screen_faded_in();
        if !up {
            self.up_since = 0;
            return;
        }
        if self.up_since == 0 {
            self.up_since = now;
        }
        if now.wrapping_sub(self.up_since) < 3000 {
            return;
        }
        if self.ask_list {
            self.ask_list = false;
            self.list(host, true);
            self.last_list = now;
        } else if self.last_list == 0 || now.wrapping_sub(self.last_list) >= 60_000 {
            self.list(host, false);
            self.last_list = now;
        }
        if !self.kill.is_empty()
            && !self.broken
            && (self.last_kill == 0 || now.wrapping_sub(self.last_kill) >= 2000)
        {
            self.kill_step(host);
            self.last_kill = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        reset_ok: bool,
        reset_calls: usize,
        threads: Vec<(i32, u32)>,
        next_index: usize,
        next_calls: usize,
        fail_next_at: Option<usize>,
        hash_calls: Vec<i32>,
        fail_hash_id: Option<i32>,
        terminate_calls: Vec<i32>,
        fail_terminate_id: Option<i32>,
        this_result: Option<i32>,
        this_calls: usize,
        logs: Vec<String>,
        chats: Vec<(String, String, i32)>,
        log_name_value: String,
        env_result: Option<String>,
        env_calls: Vec<String>,
        ini_result: String,
        ini_calls: Vec<(String, String)>,
        ped: bool,
        loading: bool,
        faded: bool,
        ped_calls: usize,
        loading_calls: usize,
        faded_calls: usize,
        events: Vec<&'static str>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                reset_ok: true,
                reset_calls: 0,
                threads: Vec::new(),
                next_index: 0,
                next_calls: 0,
                fail_next_at: None,
                hash_calls: Vec::new(),
                fail_hash_id: None,
                terminate_calls: Vec::new(),
                fail_terminate_id: None,
                this_result: Some(55),
                this_calls: 0,
                logs: Vec::new(),
                chats: Vec::new(),
                log_name_value: "vimp.log".to_string(),
                env_result: None,
                env_calls: Vec::new(),
                ini_result: String::new(),
                ini_calls: Vec::new(),
                ped: true,
                loading: false,
                faded: true,
                ped_calls: 0,
                loading_calls: 0,
                faded_calls: 0,
                events: Vec::new(),
            }
        }

        fn with_threads(threads: &[(i32, u32)]) -> Self {
            let mut host = Mock::new();
            host.threads = threads.to_vec();
            host
        }

        fn clear(&mut self) {
            self.logs.clear();
            self.chats.clear();
            self.events.clear();
            self.terminate_calls.clear();
            self.hash_calls.clear();
            self.next_calls = 0;
            self.reset_calls = 0;
            self.ped_calls = 0;
            self.loading_calls = 0;
            self.faded_calls = 0;
            self.this_calls = 0;
        }
    }

    impl Host for Mock {
        fn native_reset_iter(&mut self) -> bool {
            self.events.push("reset");
            self.reset_calls += 1;
            self.next_index = 0;
            self.reset_ok
        }

        fn native_next_thread(&mut self) -> Option<i32> {
            self.events.push("next");
            let call = self.next_calls;
            self.next_calls += 1;
            if self.fail_next_at == Some(call) {
                return None;
            }
            let id = self
                .threads
                .get(self.next_index)
                .map(|entry| entry.0)
                .unwrap_or(0);
            self.next_index += 1;
            Some(id)
        }

        fn native_hash_of(&mut self, id: i32) -> Option<u32> {
            self.events.push("hash");
            self.hash_calls.push(id);
            if self.fail_hash_id == Some(id) {
                return None;
            }
            self.threads
                .iter()
                .find(|entry| entry.0 == id)
                .map(|entry| entry.1)
        }

        fn native_terminate(&mut self, id: i32) -> bool {
            self.events.push("terminate");
            self.terminate_calls.push(id);
            self.fail_terminate_id != Some(id)
        }

        fn native_this_thread(&mut self) -> Option<i32> {
            self.events.push("this");
            self.this_calls += 1;
            self.this_result
        }

        fn log(&mut self, line: String) {
            self.events.push("log");
            self.logs.push(line);
        }

        fn chat_note(&mut self, tag: &str, message: &str, color: i32) {
            self.events.push("chat");
            self.chats.push((tag.to_string(), message.to_string(), color));
        }

        fn env_var(&mut self, name: &str) -> Option<String> {
            self.events.push("env");
            self.env_calls.push(name.to_string());
            self.env_result.clone()
        }

        fn ini_string(&mut self, key: &str, default: &str) -> String {
            self.events.push("ini");
            self.ini_calls.push((key.to_string(), default.to_string()));
            self.ini_result.clone()
        }

        fn log_name(&mut self) -> String {
            self.events.push("log_name");
            self.log_name_value.clone()
        }

        fn ped_valid(&mut self) -> bool {
            self.events.push("ped");
            self.ped_calls += 1;
            self.ped
        }

        fn loading_screen_active(&mut self) -> bool {
            self.events.push("loading");
            self.loading_calls += 1;
            self.loading
        }

        fn screen_faded_in(&mut self) -> bool {
            self.events.push("faded");
            self.faded_calls += 1;
            self.faded
        }
    }

    #[test]
    fn constants_hashes_and_labels_match_client() {
        assert_eq!(K_RESET_ITER, 0x2327_97B2_C6C7_D147);
        assert_eq!(K_NEXT_ITER, 0x817C_8283_C31C_04E9);
        assert_eq!(K_HASH_OF, 0xCA4D_7C2F_8DB3_4762);
        assert_eq!(K_TERMINATE, 0xBF15_E5AD_7812_AD51);
        assert_eq!(K_THIS_THREAD, 0x9410_969F_AAAD_A3CB);
        assert_eq!(K_MAX_THREADS, 1024);
        assert_eq!(K_SUN, 0xFFD166);
        assert_eq!(K_GUESSES.len(), 65);
        assert_eq!(K_GUESSES[0], "main");
        assert_eq!(K_GUESSES[K_GUESSES.len() - 1], "lucia");
        assert_eq!(joaat(""), 0);
        assert_eq!(joaat("MAIN"), joaat("main"));
        assert_eq!(joaat("PhOnE"), joaat("phone"));
        assert_ne!(joaat("main"), joaat("phone"));
        let h = joaat("phone");
        assert_eq!(guess(h), Some("phone"));
        assert_eq!(label(h), format!("0x{:08X} (phone?)", h));
        assert_eq!(guess(0xDEAD_BEEF), None);
        assert_eq!(label(0xDEAD_BEEF), "0xDEADBEEF");
        for &name in K_GUESSES {
            assert_eq!(guess(joaat(name)), Some(name));
        }
        let mut unique = BTreeSet::new();
        for &name in K_GUESSES {
            unique.insert(joaat(name));
        }
        assert_eq!(unique.len(), K_GUESSES.len());
    }

    #[test]
    fn add_kills_parses_numbers_hex_octal_and_names() {
        let mut g = GameScripts::new();
        g.add_kills("123, 456;0x1F 0;4294967295 4294967296 name ,12x ;0x 0x10 010");
        let expected: BTreeSet<u32> = [
            123,
            456,
            0x1F,
            0xFFFF_FFFF,
            joaat("name"),
            joaat("12x"),
            joaat("0x"),
            0x10,
            0o10,
        ]
        .into_iter()
        .collect();
        assert_eq!(g.kill(), &expected);
        assert_eq!(g.kill().len(), 9);

        let mut g = GameScripts::new();
        g.add_kills("");
        assert!(g.kill().is_empty());
        g.add_kills(",, ;;  ");
        assert!(g.kill().is_empty());
        g.add_kills("123 123 ,123");
        assert_eq!(g.kill().len(), 1);

        let mut g = GameScripts::new();
        g.add_kills("Main JASON phone");
        assert_eq!(g.kill().len(), 3);
        assert!(g.kill().contains(&joaat("main")));
        assert!(g.kill().contains(&joaat("jason")));
        assert!(g.kill().contains(&joaat("phone")));

        let mut g = GameScripts::new();
        g.add_kills(" +42 -1 0x 99999999999999999999999999 12abc");
        let expected: BTreeSet<u32> = [42, joaat("0x"), joaat("12abc")].into_iter().collect();
        assert_eq!(g.kill(), &expected);
    }

    #[test]
    fn command_toggles_list_kill_and_reports_changes() {
        let mut g = GameScripts::new();
        let mut host = Mock::new();
        assert!(!g.command(&mut host, ""));
        assert!(!g.command(&mut host, "/"));
        assert!(!g.command(&mut host, "scripts "));
        assert!(!g.command(&mut host, "Scripts"));
        assert!(!g.command(&mut host, "scripts killer 5"));
        assert!(host.logs.is_empty() && host.chats.is_empty());
        assert!(!g.ask_list());

        assert!(g.command(&mut host, "scripts"));
        assert!(g.ask_list());
        assert!(g.command(&mut host, "/scripts"));
        assert!(g.ask_list());
        assert!(host.chats.is_empty());

        g.last_kill = 999;
        assert!(g.command(&mut host, "scripts kill 0x20 phone,0x20"));
        assert_eq!(g.kill().len(), 2);
        assert!(g.kill().contains(&32));
        assert!(g.kill().contains(&joaat("phone")));
        assert_eq!(g.last_kill(), 0);
        assert_eq!(
            host.chats,
            vec![(
                "scripts".to_string(),
                "ending it now and whenever it comes back".to_string(),
                K_SUN
            )]
        );

        g.last_kill = 777;
        assert!(g.command(&mut host, "/scripts kill 0x20 999999999999"));
        assert_eq!(g.kill().len(), 2);
        assert_eq!(g.last_kill(), 0);
        assert_eq!(host.chats.len(), 2);
        assert_eq!(host.chats[1].1, "not a hash or a name");
        assert_eq!(host.chats[1].2, K_SUN);
        assert!(host.logs.is_empty());
    }

    #[test]
    fn walk_collects_threads_and_stops_at_zero_or_fault() {
        let mut g = GameScripts::new();
        let mut host = Mock::with_threads(&[(10, 100), (20, 200), (30, 300)]);
        assert_eq!(g.walk(&mut host), Ok(vec![(10, 100), (20, 200), (30, 300)]));
        assert_eq!(host.events, vec!["reset", "next", "hash", "next", "hash", "next", "hash", "next"]);
        assert_eq!(host.hash_calls, vec![10, 20, 30]);
        assert_eq!(host.next_calls, 4);

        let mut host = Mock::with_threads(&[(10, 100), (20, 200)]);
        host.fail_hash_id = Some(20);
        assert_eq!(g.walk(&mut host), Err(()));
        assert_eq!(host.hash_calls, vec![10, 20]);

        let mut host = Mock::with_threads(&[(10, 100), (20, 200)]);
        host.fail_next_at = Some(1);
        assert_eq!(g.walk(&mut host), Err(()));
        assert_eq!(host.hash_calls, vec![10]);
        assert_eq!(host.next_calls, 2);

        let mut host = Mock::with_threads(&[(10, 100)]);
        host.reset_ok = false;
        assert_eq!(g.walk(&mut host), Err(()));
        assert_eq!(host.events, vec!["reset"]);
        assert_eq!(host.next_calls, 0);

        let mut host = Mock::new();
        assert_eq!(g.walk(&mut host), Ok(Vec::new()));
        assert_eq!(host.next_calls, 1);

        let mut host = Mock::new();
        host.threads = (1..=1025).map(|i| (i, i as u32)).collect();
        let out = g.walk(&mut host).unwrap();
        assert_eq!(out.len(), 1024);
        assert_eq!(out[0], (1, 1));
        assert_eq!(out[1023], (1024, 1024));
        assert_eq!(host.next_calls, 1024);
        assert_eq!(host.hash_calls.len(), 1024);
    }

    #[test]
    fn terminate_and_this_thread_report_host_results() {
        let mut g = GameScripts::new();
        let mut host = Mock::new();
        assert!(g.terminate(&mut host, 12));
        host.fail_terminate_id = Some(13);
        assert!(!g.terminate(&mut host, 13));
        assert_eq!(host.terminate_calls, vec![12, 13]);

        assert_eq!(g.this_thread(&mut host), 55);
        host.this_result = None;
        assert_eq!(g.this_thread(&mut host), -1);
        host.this_result = Some(-1);
        assert_eq!(g.this_thread(&mut host), -1);
        assert_eq!(host.this_calls, 3);
    }

    #[test]
    fn list_logs_new_hashes_chats_all_and_marks_own_thread() {
        let phone = joaat("phone");
        let mut g = GameScripts::new();
        g.self_thread = 10;
        let mut host = Mock::with_threads(&[(10, phone), (20, 0xDEAD_BEEF), (30, phone)]);
        g.list(&mut host, false);
        assert_eq!(
            host.logs,
            vec![
                format!("game scripts: thread 10 {} [ours]", label(phone)),
                "game scripts: thread 20 0xDEADBEEF".to_string(),
                "game scripts: 3 running, 2 not seen before".to_string(),
            ]
        );
        assert!(host.chats.is_empty());
        assert_eq!(g.seen().len(), 2);
        assert!(g.seen().contains(&phone));
        assert!(g.seen().contains(&0xDEAD_BEEF));

        host.logs.clear();
        g.list(&mut host, false);
        assert_eq!(
            host.logs,
            vec!["game scripts: 3 running, 0 not seen before".to_string()]
        );

        host.logs.clear();
        host.chats.clear();
        host.log_name_value = "custom.log".to_string();
        g.list(&mut host, true);
        assert_eq!(
            host.logs,
            vec![
                format!("game scripts: thread 10 {} [ours]", label(phone)),
                "game scripts: thread 20 0xDEADBEEF".to_string(),
                format!("game scripts: thread 30 {}", label(phone)),
                "game scripts: 3 running, 0 not seen before".to_string(),
            ]
        );
        assert_eq!(
            host.chats,
            vec![
                (
                    "scripts".to_string(),
                    format!("10  {}  ours", label(phone)),
                    K_SUN
                ),
                ("scripts".to_string(), "20  0xDEADBEEF".to_string(), K_SUN),
                (
                    "scripts".to_string(),
                    format!("30  {}", label(phone)),
                    K_SUN
                ),
                (
                    "scripts".to_string(),
                    "3 running (list in custom.log)".to_string(),
                    K_SUN
                ),
            ]
        );

        let mut g = GameScripts::new();
        let mut host = Mock::with_threads(&[(1, phone)]);
        g.list(&mut host, true);
        assert_eq!(
            host.logs,
            vec![
                format!("game scripts: thread 1 {}", label(phone)),
                "game scripts: 1 running, 1 not seen before".to_string(),
            ]
        );
        assert_eq!(
            host.chats,
            vec![
                ("scripts".to_string(), format!("1  {}", label(phone)), K_SUN),
                (
                    "scripts".to_string(),
                    "1 running (list in vimp.log)".to_string(),
                    K_SUN
                ),
            ]
        );
    }

    #[test]
    fn list_walk_fault_breaks_and_logs_once_per_call() {
        let mut g = GameScripts::new();
        let mut host = Mock::new();
        host.reset_ok = false;
        g.list(&mut host, true);
        assert!(g.broken());
        assert!(g.seen().is_empty());
        assert!(host.chats.is_empty());
        assert_eq!(
            host.logs,
            vec!["game scripts: walking the threads failed (guarded); not tried again"]
        );
        assert_eq!(host.events, vec!["reset", "log"]);
    }

    #[test]
    fn kill_step_ends_matching_threads_skips_self_and_own_count() {
        let h_a = joaat("phone");
        let h_b = joaat("main");
        let h_c = joaat("jason");
        let mut g = GameScripts::new();
        g.self_thread = 1;
        g.kill.insert(h_a);
        g.kill.insert(h_b);
        let mut host = Mock::with_threads(&[(1, h_a), (2, h_a), (3, h_b), (4, h_c)]);
        g.kill_step(&mut host);
        assert_eq!(host.terminate_calls, vec![2, 3]);
        assert_eq!(g.ended().get(&h_a), Some(&1));
        assert_eq!(g.ended().get(&h_b), Some(&1));
        assert_eq!(g.ended().get(&h_c), None);
        assert!(!g.broken());
        assert_eq!(
            host.logs,
            vec![
                format!("game scripts: ended thread 2 {} (1 times)", label(h_a)),
                format!("game scripts: ended thread 3 {} (1 times)", label(h_b)),
            ]
        );

        let mut g = GameScripts::new();
        g.kill.insert(h_a);
        let mut host = Mock::with_threads(&[(1, h_a)]);
        g.self_thread = 1;
        g.kill_step(&mut host);
        assert!(host.terminate_calls.is_empty());
        assert!(g.ended().is_empty());
        assert!(host.logs.is_empty());

        let mut g = GameScripts::new();
        g.kill.insert(h_a);
        let mut host = Mock::with_threads(&[(2, h_b)]);
        g.kill_step(&mut host);
        assert!(host.terminate_calls.is_empty());
        assert!(host.logs.is_empty());
    }

    #[test]
    fn kill_step_logs_first_three_and_every_fiftieth_ending() {
        let h = joaat("phone");
        let mut g = GameScripts::new();
        g.kill.insert(h);
        let mut host = Mock::with_threads(&[(9, h)]);
        for _ in 0..50 {
            g.kill_step(&mut host);
        }
        assert_eq!(host.terminate_calls.len(), 50);
        assert_eq!(g.ended().get(&h), Some(&50));
        assert_eq!(host.logs.len(), 4);
        assert!(host.logs[0].contains("ended thread 9") && host.logs[0].ends_with("(1 times)"));
        assert!(host.logs[1].ends_with("(2 times)"));
        assert!(host.logs[2].ends_with("(3 times)"));
        assert!(host.logs[3].ends_with("(50 times)"));
    }

    #[test]
    fn kill_step_failure_marks_broken_and_stops_remaining_threads() {
        let h_a = joaat("phone");
        let h_b = joaat("main");
        let mut g = GameScripts::new();
        g.kill.insert(h_a);
        g.kill.insert(h_b);
        let mut host = Mock::with_threads(&[(2, h_a), (3, h_b)]);
        host.fail_terminate_id = Some(2);
        g.kill_step(&mut host);
        assert_eq!(host.terminate_calls, vec![2]);
        assert_eq!(g.ended().get(&h_a), Some(&1));
        assert_eq!(g.ended().get(&h_b), None);
        assert!(g.broken());
        assert_eq!(
            host.logs,
            vec![format!(
                "game scripts: TERMINATE_THREAD 2 {} failed (guarded); not tried again",
                label(h_a)
            )]
        );

        let mut g = GameScripts::new();
        let mut host = Mock::new();
        host.reset_ok = false;
        g.kill_step(&mut host);
        assert!(g.broken());
        assert!(g.ended().is_empty());
        assert_eq!(
            host.logs,
            vec!["game scripts: walking the threads failed (guarded); not tried again"]
        );
    }

    #[test]
    fn step_initialization_reads_ini_env_and_thread_once() {
        let mut g = GameScripts::new();
        let mut host = Mock::new();
        host.ini_result = "0x10,phone".to_string();
        host.env_result = Some("gas,0x10".to_string());
        host.this_result = Some(55);
        host.ped = false;
        g.step(&mut host, 1000);
        assert!(g.started());
        assert_eq!(g.self_thread(), 55);
        assert_eq!(
            g.kill().iter().copied().collect::<Vec<_>>(),
            vec![16, joaat("phone"), joaat("gas")].into_iter().collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>()
        );
        assert_eq!(host.ini_calls, vec![("kill_scripts".to_string(), "".to_string())]);
        assert_eq!(host.env_calls, vec!["VIMP_KILL_SCRIPTS".to_string()]);
        assert_eq!(host.this_calls, 1);
        assert_eq!(host.logs.len(), 1);
        assert!(host.logs[0].starts_with("game scripts: our thread 55; ending 3 script(s) when they run"));
        assert_eq!(host.ped_calls, 1);
        assert_eq!(host.loading_calls, 0);
        assert_eq!(host.faded_calls, 0);
        assert_eq!(g.up_since(), 0);

        host.clear();
        g.step(&mut host, 2000);
        assert_eq!(host.ini_calls.len(), 1);
        assert_eq!(host.env_calls.len(), 1);
        assert_eq!(host.this_calls, 0);
        assert_eq!(host.logs.len(), 0);
        assert_eq!(host.ped_calls, 1);
        assert_eq!(g.self_thread(), 55);

        let mut g = GameScripts::new();
        let mut host = Mock::new();
        host.this_result = None;
        g.step(&mut host, 500);
        assert_eq!(g.self_thread(), -1);
        assert_eq!(host.ini_calls.len(), 1);
        assert_eq!(host.env_calls.len(), 1);
        assert!(g.kill().is_empty());
        assert_eq!(
            host.logs,
            vec!["game scripts: our thread -1; ending 0 script(s) when they run"]
        );

        let mut g = GameScripts::new();
        g.broken = true;
        let mut host = Mock::new();
        host.ini_result = "5".to_string();
        host.this_result = Some(9);
        g.step(&mut host, 500);
        assert!(g.started());
        assert_eq!(g.kill().len(), 1);
        assert_eq!(host.logs.len(), 1);
        assert_eq!(host.ped_calls, 0);
        assert_eq!(host.ini_calls.len(), 1);
    }

    #[test]
    fn step_waits_three_seconds_after_up_and_lists_every_minute() {
        let mut g = GameScripts::new();
        g.started = true;
        let mut host = Mock::new();
        g.step(&mut host, 1000);
        assert_eq!(g.up_since(), 1000);
        assert_eq!(host.ped_calls, 1);
        assert_eq!(host.loading_calls, 1);
        assert_eq!(host.faded_calls, 1);
        assert_eq!(host.reset_calls, 0);
        assert!(host.logs.is_empty());

        g.step(&mut host, 3999);
        assert_eq!(g.up_since(), 1000);
        assert_eq!(host.reset_calls, 0);
        assert!(host.logs.is_empty());

        g.step(&mut host, 4000);
        assert_eq!(g.up_since(), 1000);
        assert_eq!(g.last_list(), 4000);
        assert_eq!(host.reset_calls, 1);
        assert_eq!(host.logs, vec!["game scripts: 0 running, 0 not seen before"]);

        host.clear();
        g.step(&mut host, 63_999);
        assert_eq!(host.reset_calls, 0);
        assert!(host.logs.is_empty());
        assert_eq!(g.last_list(), 4000);

        g.step(&mut host, 64_000);
        assert_eq!(g.last_list(), 64_000);
        assert_eq!(host.reset_calls, 1);
        assert_eq!(host.logs, vec!["game scripts: 0 running, 0 not seen before"]);

        host.clear();
        host.ped = false;
        g.step(&mut host, 100_000);
        assert_eq!(g.up_since(), 0);
        assert_eq!(host.ped_calls, 1);
        assert_eq!(host.loading_calls, 0);
        assert_eq!(host.faded_calls, 0);

        host.ped = true;
        g.step(&mut host, 100_001);
        assert_eq!(g.up_since(), 100_001);
        assert_eq!(host.loading_calls, 1);
        assert_eq!(host.faded_calls, 1);
        g.step(&mut host, 103_000);
        assert_eq!(host.reset_calls, 0);
        g.step(&mut host, 103_001);
        assert_eq!(host.reset_calls, 0);
        assert_eq!(g.last_list(), 64_000);
        g.step(&mut host, 124_000);
        assert_eq!(host.reset_calls, 1);
        assert_eq!(g.last_list(), 124_000);
    }

    #[test]
    fn step_up_check_short_circuits_in_game_call_order() {
        let mut g = GameScripts::new();
        g.started = true;
        let mut host = Mock::new();
        host.ped = false;
        host.loading = true;
        host.faded = false;
        g.step(&mut host, 100);
        assert_eq!(host.events, vec!["ped"]);
        assert_eq!(g.up_since(), 0);

        host.clear();
        host.ped = true;
        g.step(&mut host, 200);
        assert_eq!(host.events, vec!["ped", "loading"]);
        assert_eq!(g.up_since(), 0);

        host.clear();
        host.loading = false;
        g.step(&mut host, 300);
        assert_eq!(host.events, vec!["ped", "loading", "faded"]);
        assert_eq!(g.up_since(), 0);

        host.clear();
        host.faded = true;
        g.step(&mut host, 400);
        assert_eq!(host.events, vec!["ped", "loading", "faded"]);
        assert_eq!(g.up_since(), 400);
    }

    #[test]
    fn step_ask_list_forces_chat_listing_then_resumes_interval() {
        let phone = joaat("phone");
        let mut g = GameScripts::new();
        g.started = true;
        g.up_since = 1000;
        g.ask_list = true;
        let mut host = Mock::with_threads(&[(10, phone)]);
        g.step(&mut host, 5000);
        assert!(!g.ask_list());
        assert_eq!(g.last_list(), 5000);
        assert_eq!(host.reset_calls, 1);
        assert!(!host.chats.is_empty());
        assert_eq!(
            host.logs,
            vec![
                format!("game scripts: thread 10 {}", label(phone)),
                "game scripts: 1 running, 1 not seen before".to_string(),
            ]
        );

        host.clear();
        g.step(&mut host, 60_000);
        assert_eq!(host.reset_calls, 0);
        assert_eq!(g.last_list(), 5000);
        assert!(host.chats.is_empty());

        g.step(&mut host, 65_000);
        assert_eq!(host.reset_calls, 1);
        assert_eq!(g.last_list(), 65_000);
        assert!(host.chats.is_empty());
        assert_eq!(host.logs, vec!["game scripts: 1 running, 0 not seen before"]);
    }

    #[test]
    fn step_runs_kill_every_two_seconds_and_stops_when_broken() {
        let h = joaat("phone");
        let mut g = GameScripts::new();
        g.started = true;
        g.up_since = 1000;
        g.kill.insert(h);
        let mut host = Mock::with_threads(&[(7, h)]);
        g.step(&mut host, 4000);
        assert_eq!(g.last_list(), 4000);
        assert_eq!(g.last_kill(), 4000);
        assert_eq!(host.terminate_calls, vec![7]);
        assert_eq!(g.ended().get(&h), Some(&1));
        assert_eq!(host.reset_calls, 2);
        assert_eq!(host.logs.len(), 3);

        host.clear();
        g.step(&mut host, 5999);
        assert!(host.terminate_calls.is_empty());
        assert_eq!(g.ended().get(&h), Some(&1));
        assert_eq!(host.reset_calls, 0);
        assert_eq!(g.last_kill(), 4000);

        g.step(&mut host, 6000);
        assert_eq!(g.last_kill(), 6000);
        assert_eq!(g.ended().get(&h), Some(&2));
        assert_eq!(host.terminate_calls, vec![7]);
        assert_eq!(host.reset_calls, 1);

        let mut g = GameScripts::new();
        g.started = true;
        g.up_since = 1000;
        g.ask_list = true;
        g.kill.insert(h);
        let mut host = Mock::with_threads(&[(7, h)]);
        host.reset_ok = false;
        g.step(&mut host, 4000);
        assert!(g.broken());
        assert!(!g.ask_list());
        assert_eq!(g.last_list(), 4000);
        assert_eq!(g.last_kill(), 0);
        assert!(host.terminate_calls.is_empty());
        assert!(host.chats.is_empty());
        assert_eq!(
            host.logs,
            vec!["game scripts: walking the threads failed (guarded); not tried again"]
        );
    }

    #[test]
    fn step_returns_early_when_broken_after_initialization() {
        let mut g = GameScripts::new();
        g.broken = true;
        let mut host = Mock::new();
        g.step(&mut host, 1000);
        assert!(g.started());
        assert_eq!(host.ped_calls, 0);
        assert_eq!(host.logs.len(), 1);
        assert_eq!(host.ini_calls.len(), 1);
        assert_eq!(host.this_calls, 1);
    }
}
