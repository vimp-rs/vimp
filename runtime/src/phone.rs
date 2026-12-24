use crate::natives::joaat_str;

pub const K_PRESS_MS: u64 = 150;
pub const VK_ESCAPE: i32 = 0x1B;
pub const K_ACTIONS: usize = 512;
pub const K_GROUPS: usize = 3;
pub const K_NAME_COUNT: usize = 12;
pub const K_NAMES: [&str; K_NAME_COUNT] = [
    "INPUT_PHONE",
    "INPUT_CELLPHONE_UP",
    "INPUT_CELLPHONE_SELECT",
    "INPUT_CELLPHONE_CANCEL",
    "INPUT_MOVE_UP_ONLY",
    "INPUT_MOVE_UD",
    "INPUT_SPRINT",
    "INPUT_JUMP",
    "INPUT_ENTER",
    "INPUT_FRONTEND_UP",
    "INPUT_FRONTEND_ACCEPT",
    "INPUT_VEH_ACCELERATE",
];
pub const K_HELD_DOWN: i16 = i16::MIN;
pub const K_DEFAULT_ACTION: u32 = 0x4CF8_71D0;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub phone_off: bool,
    pub phone_put_away: bool,
    pub phone_action: u32,
    pub phone_action_on: bool,
    pub phone_keys: Vec<i32>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            phone_off: true,
            phone_put_away: false,
            phone_action: K_DEFAULT_ACTION,
            phone_action_on: true,
            phone_keys: vec![i32::from(b'T')],
        }
    }
}

fn parse_prefix_u32(text: &str, radix: u32) -> u32 {
    let mut value: u64 = 0;
    for ch in text.chars() {
        let Some(digit) = ch.to_digit(radix) else {
            break;
        };
        value = value.saturating_mul(radix as u64).saturating_add(digit as u64);
        if value > u64::from(u32::MAX) {
            value = u64::from(u32::MAX);
        }
    }
    value as u32
}

impl Config {
    pub fn from_ini(
        disable_phone: Option<&str>,
        phone_action: Option<&str>,
        phone_key: Option<&str>,
    ) -> Config {
        let dp = disable_phone.unwrap_or("1");
        let pa = phone_action.unwrap_or("INPUT_PHONE");
        let key_text = phone_key.unwrap_or("T");
        let phone_off = dp != "0";
        let phone_put_away = dp == "2";
        let phone_action_on = pa != "-1" && pa != "none" && !pa.is_empty();
        let mut action = K_DEFAULT_ACTION;
        if pa.starts_with("0x") || pa.starts_with("0X") {
            action = parse_prefix_u32(&pa[2..], 16);
        } else if pa
            .as_bytes()
            .first()
            .map(|b| b.is_ascii_digit())
            .unwrap_or(false)
        {
            action = parse_prefix_u32(pa, 10);
        } else if phone_action_on {
            action = joaat_str(pa);
        }
        let mut keys = Vec::new();
        for part in key_text.split(',') {
            let vk = vimp_ui::key_by_name(part);
            if vk != 0 {
                keys.push(vk);
            }
        }
        Config {
            phone_off,
            phone_put_away,
            phone_action: action,
            phone_action_on,
            phone_keys: keys,
        }
    }
}

pub trait Host {
    fn load_real(&mut self) -> bool;
    fn real_key_state(&mut self, vk: i32) -> i16;
    fn tick_count(&mut self) -> u64;
    fn hide_button(&mut self, vk: i32, state: i16) -> bool;
    fn self_module(&mut self) -> u64;
    fn vicehook_module(&mut self) -> Option<u64>;
    fn windows_dir(&mut self) -> String;
    fn process_modules(&mut self) -> Vec<(u64, String)>;
    fn patch_imports(&mut self, module: u64) -> usize;
    fn restore_imports(&mut self, module: u64);
    fn now_ms(&mut self) -> u64;
    fn log(&mut self, line: &str);
    fn chat_note(&mut self, tag: &str, text: &str);
    fn log_name(&mut self) -> String;
    fn ped_valid(&mut self, me: u64) -> bool;
    fn entity_speed(&mut self, me: u64) -> Option<f32>;
    fn control_state(&mut self, group: i32, action: u32) -> Option<(bool, bool)>;
    fn disable_control(&mut self, action: u32) -> bool;
    fn phone_task(&mut self, me: u64) -> Option<bool>;
    fn put_away(&mut self, me: u64) -> bool;
    fn threads(&mut self) -> Vec<(u32, u32)>;
}

#[derive(Debug, Clone)]
pub struct Keyfilter {
    pub hide: [bool; 256],
    pub any: bool,
    pub kept: i64,
    pub extra: Vec<i32>,
    pub done: Vec<u64>,
    pub entries: i32,
    pub next_look: u64,
    pub looks: i32,
    pub esc_hide_until: u64,
    pub press_vk: i32,
    pub press_until: u64,
    pub real_loaded: bool,
}

impl Default for Keyfilter {
    fn default() -> Self {
        Keyfilter::new()
    }
}

impl Keyfilter {
    pub fn new() -> Self {
        Keyfilter {
            hide: [false; 256],
            any: false,
            kept: 0,
            extra: Vec::new(),
            done: Vec::new(),
            entries: 0,
            next_look: 0,
            looks: 0,
            esc_hide_until: 0,
            press_vk: 0,
            press_until: 0,
            real_loaded: false,
        }
    }

    pub fn hook<H: Host>(&mut self, host: &mut H, vk: i32) -> i16 {
        if vk > 0 && vk == self.press_vk && host.tick_count() < self.press_until {
            return K_HELD_DOWN;
        }
        let r = if self.real_loaded {
            host.real_key_state(vk)
        } else {
            0
        };
        if host.hide_button(vk, r) {
            return 0;
        }
        if r != 0
            && vk > 0
            && vk < 256
            && self.any
            && self.hide[vk as usize]
        {
            self.kept += 1;
            return 0;
        }
        r
    }

    pub fn look<H: Host>(&mut self, host: &mut H) {
        if !self.real_loaded {
            self.real_loaded = host.load_real();
        }
        if !self.real_loaded {
            return;
        }
        let self_mod = host.self_module();
        let vh = host.vicehook_module();
        let win_lower = host.windows_dir().to_ascii_lowercase();
        let modules = host.process_modules();
        for (m, path) in modules {
            if m == self_mod || Some(m) == vh {
                continue;
            }
            if self.done.contains(&m) {
                continue;
            }
            self.done.push(m);
            if !win_lower.is_empty() && path.to_ascii_lowercase().starts_with(&win_lower) {
                continue;
            }
            let n = host.patch_imports(m);
            if n == 0 {
                continue;
            }
            self.entries += n as i32;
            let name = path.rsplit('\\').next().unwrap_or(path.as_str());
            host.log(&format!(
                "keys: the game asks VI:MP first (phone_key, console_key, the mouse's buttons under a page): {} import(s) of GetAsyncKeyState in {}",
                n, name
            ));
        }
    }

    pub fn restore<H: Host>(&mut self, host: &mut H) {
        if !self.real_loaded {
            return;
        }
        let done = self.done.clone();
        for m in done {
            host.restore_imports(m);
        }
    }

    pub fn press<H: Host>(&mut self, host: &mut H, vk: i32, ms: u64) -> bool {
        if self.entries == 0 {
            self.look(host);
        }
        if self.entries == 0 {
            return false;
        }
        self.press_vk = vk;
        self.press_until = host.tick_count().wrapping_add(ms);
        true
    }

    pub fn step<H: Host>(&mut self, host: &mut H, keys: &[i32], on: bool, now: u64) {
        let mut want = [false; 256];
        let mut any = false;
        if on {
            for &k in keys {
                if k > 0 && k < 256 {
                    want[k as usize] = true;
                    any = true;
                }
            }
        }
        for &k in &self.extra {
            if k > 0 && k < 256 {
                want[k as usize] = true;
                any = true;
            }
        }
        if host.tick_count() < self.esc_hide_until {
            want[VK_ESCAPE as usize] = true;
            any = true;
        }
        for k in 0..256 {
            self.hide[k] = want[k];
        }
        self.any = any;
        if now < self.next_look {
            return;
        }
        self.looks += 1;
        self.next_look = now.wrapping_add(if self.looks < 30 { 2000 } else { 30000 });
        self.look(host);
        if self.looks == 30 && self.entries == 0 {
            host.log("keys: no module of the game imports GetAsyncKeyState: phone_key cannot keep the key from it, nor a page the mouse's buttons");
        }
    }
}

#[derive(Debug, Clone)]
pub struct Phone {
    pub probe_until: u64,
    pub said: bool,
    pub in_task: bool,
    pub broken: bool,
    pub probe_moved: bool,
    pub put_broken: bool,
    pub probe_seen: i32,
    pub held: [[bool; K_ACTIONS]; K_GROUPS],
    pub name_held: [[bool; K_NAME_COUNT]; K_GROUPS],
    pub last_task_check: u64,
    pub last_put: u64,
    pub last_said_action: i64,
    pub last_said_key: i32,
    pub kept_said: i64,
    pub pause_broken: bool,
}

impl Default for Phone {
    fn default() -> Self {
        Phone::new()
    }
}

impl Phone {
    pub fn new() -> Self {
        Phone {
            probe_until: 0,
            said: false,
            in_task: false,
            broken: false,
            probe_moved: false,
            put_broken: false,
            probe_seen: 0,
            held: [[false; K_ACTIONS]; K_GROUPS],
            name_held: [[false; K_NAME_COUNT]; K_GROUPS],
            last_task_check: 0,
            last_put: 0,
            last_said_action: -2,
            last_said_key: -1,
            kept_said: 0,
            pause_broken: false,
        }
    }

    pub fn command<H: Host>(&mut self, host: &mut H, line: &str) -> bool {
        if line != "controls" && line != "/controls" {
            return false;
        }
        self.probe_until = host.now_ms().wrapping_add(15000);
        self.probe_seen = 0;
        self.probe_moved = false;
        self.held = [[false; K_ACTIONS]; K_GROUPS];
        self.name_held = [[false; K_NAME_COUNT]; K_GROUPS];
        host.log(&format!(
            "controls: listening for 15 s (IS_CONTROL_JUST_PRESSED and IS_CONTROL_PRESSED, groups 0-2, actions 0-{} and {} of V's names)",
            K_ACTIONS - 1,
            K_NAME_COUNT
        ));
        let note = format!(
            "15 s: walk a few steps, then open the phone; the numbers go to {}",
            host.log_name()
        );
        host.chat_note("controls", &note);
        true
    }

    fn saw<H: Host>(&mut self, host: &mut H, how: &str, group: usize, what: &str) {
        self.probe_seen += 1;
        host.log(&format!(
            "controls: group {} action {} {}",
            group, what, how
        ));
        host.chat_note(
            "controls",
            &format!("group {} action {} {}", group, what, how),
        );
    }

    pub fn probe<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if self.probe_until != 0 && now < self.probe_until {
            if host.ped_valid(me) {
                if let Some(speed) = host.entity_speed(me) {
                    if speed > 1.0 {
                        self.probe_moved = true;
                    }
                }
            }
            for group in 0..K_GROUPS {
                if self.probe_until == 0 {
                    break;
                }
                for a in 0..K_ACTIONS {
                    let Some((just, held)) = host.control_state(group as i32, a as u32)
                    else {
                        host.log(&format!(
                            "controls: IS_CONTROL_JUST_PRESSED / IS_CONTROL_PRESSED failed (group {} action {}); stopped",
                            group, a
                        ));
                        self.probe_until = 0;
                        break;
                    };
                    let what = a.to_string();
                    if just {
                        self.saw(host, "just pressed", group, &what);
                    } else if held && !self.held[group][a] {
                        self.saw(host, "pressed (held)", group, &what);
                    }
                    self.held[group][a] = held;
                }
                for i in 0..K_NAME_COUNT {
                    if self.probe_until == 0 {
                        break;
                    }
                    let hash = joaat_str(K_NAMES[i]);
                    let Some((just, held)) = host.control_state(group as i32, hash) else {
                        continue;
                    };
                    let what = format!("{} (0x{:08X})", K_NAMES[i], hash);
                    if just {
                        self.saw(host, "just pressed", group, &what);
                    } else if held && !self.name_held[group][i] {
                        self.saw(host, "pressed (held)", group, &what);
                    }
                    self.name_held[group][i] = held;
                }
            }
        } else if self.probe_until != 0 {
            self.probe_until = 0;
            if self.probe_seen != 0 {
                host.log(&format!(
                    "controls: done, {} action(s) seen",
                    self.probe_seen
                ));
            } else if self.probe_moved {
                host.log("controls: done; NO action seen in 15 s, not even while our ped moved: these natives do not see the game's input from here (phone_action cannot be found this way)");
            } else {
                host.log("controls: done; no action seen, and our ped did not move (walk next time, to tell)");
            }
        }
    }

    pub fn step<H: Host>(
        &mut self,
        host: &mut H,
        kf: &mut Keyfilter,
        me: u64,
        now: u64,
        cfg: &mut Config,
    ) {
        kf.step(host, &cfg.phone_keys, cfg.phone_off, now);
        if host.tick_count() < kf.esc_hide_until && !self.pause_broken {
            let pause = joaat_str("INPUT_FRONTEND_PAUSE");
            let pause_alt = joaat_str("INPUT_FRONTEND_PAUSE_ALTERNATE");
            let ok = host.disable_control(pause) && host.disable_control(pause_alt);
            if !ok {
                self.pause_broken = true;
                host.log("pause: DISABLE_CONTROL_ACTION faulted (guarded): the pad's pause is not kept from the game");
            }
        }
        let keys_now = if cfg.phone_off {
            cfg.phone_keys.len() as i32
        } else {
            0
        };
        if keys_now != self.last_said_key {
            let names = cfg
                .phone_keys
                .iter()
                .map(|k| format!("0x{:02X}", k))
                .collect::<Vec<_>>()
                .join(" ");
            if keys_now != 0 {
                host.log(&format!(
                    "phone: keys kept from the game (phone_key): {}",
                    names
                ));
            } else if self.last_said_key > 0 {
                host.log("phone: phone_key reaches the game again (disable_phone=0)");
            }
            self.last_said_key = keys_now;
        }
        let kept = kf.kept;
        if kept != 0 && kept / 200 != self.kept_said / 200 {
            host.log(&format!(
                "phone: the game asked for a phone_key while down {} times",
                kept
            ));
        }
        self.kept_said = kept;
        if self.broken {
            return;
        }
        self.probe(host, me, now);
        if cfg.phone_off && cfg.phone_action_on {
            if !host.disable_control(cfg.phone_action) {
                host.log("phone: DISABLE_CONTROL_ACTION failed; phone_action is left alone");
                cfg.phone_action_on = false;
            } else if self.last_said_action != i64::from(cfg.phone_action) {
                host.log(&format!(
                    "phone: action 0x{:08X} disabled every frame (phone_action)",
                    cfg.phone_action
                ));
                self.last_said_action = i64::from(cfg.phone_action);
            }
        } else if !cfg.phone_off && self.last_said_action != -1 {
            host.log("phone: not disabled (disable_phone=0)");
            self.last_said_action = -1;
        } else if cfg.phone_off && !self.said && cfg.phone_keys.is_empty() && !cfg.phone_action_on
        {
            host.log("phone: disable_phone=1 but neither phone_key nor phone_action is set: nothing disabled");
            self.said = true;
        }
        let interval = if cfg.phone_off && cfg.phone_put_away {
            100
        } else {
            250
        };
        if host.ped_valid(me) && now.wrapping_sub(self.last_task_check) >= interval {
            self.last_task_check = now;
            let Some(in_task) = host.phone_task(me) else {
                host.log("phone: IS_PED_RUNNING_MOBILE_PHONE_TASK failed; no longer watched");
                self.last_task_check = u64::MAX >> 1;
                return;
            };
            if in_task != self.in_task {
                self.in_task = in_task;
                let list = host
                    .threads()
                    .iter()
                    .map(|&(id, h)| format!("{:08X}:{}", h, id))
                    .collect::<Vec<_>>()
                    .join(" ");
                host.log(&format!(
                    "phone: our ped {} the phone (scripts now: {})",
                    if in_task { "took out" } else { "put away" },
                    if list.is_empty() { "-" } else { list.as_str() }
                ));
            }
            if in_task
                && cfg.phone_off
                && cfg.phone_put_away
                && !self.put_broken
                && now.wrapping_sub(self.last_put) >= 500
            {
                self.last_put = now;
                if !host.put_away(me) {
                    host.log("phone: CLEAR_PED_SECONDARY_TASK failed; the phone is no longer put away");
                    self.put_broken = true;
                } else {
                    host.log("phone: put away by VI:MP (CLEAR_PED_SECONDARY_TASK, disable_phone=2)");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashSet, VecDeque};

    const ME: u64 = 7;

    struct Mock {
        load_real_ok: bool,
        load_calls: usize,
        real: BTreeMap<i32, i16>,
        tick: u64,
        hides: Vec<i32>,
        hide_calls: Vec<(i32, i16)>,
        self_mod: u64,
        vh: Option<u64>,
        win: String,
        modules: Vec<(u64, String)>,
        module_scans: usize,
        patch_counts: BTreeMap<u64, usize>,
        patched: Vec<u64>,
        restored: Vec<u64>,
        now: u64,
        logs: Vec<String>,
        notes: Vec<(String, String)>,
        log_name: String,
        ped_valid: bool,
        speed: Option<f32>,
        control_states: BTreeMap<(i32, u32), (bool, bool)>,
        fault_controls: Vec<(i32, u32)>,
        control_calls: usize,
        last_control: Option<(i32, u32)>,
        disable_fail: HashSet<u32>,
        disable_calls: Vec<u32>,
        phone_tasks: VecDeque<Option<bool>>,
        phone_task_calls: usize,
        put_results: VecDeque<bool>,
        put_calls: Vec<u64>,
        threads_list: Vec<(u32, u32)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                load_real_ok: true,
                load_calls: 0,
                real: BTreeMap::new(),
                tick: 1000,
                hides: Vec::new(),
                hide_calls: Vec::new(),
                self_mod: 1,
                vh: None,
                win: "C:\\Windows".to_string(),
                modules: Vec::new(),
                module_scans: 0,
                patch_counts: BTreeMap::new(),
                patched: Vec::new(),
                restored: Vec::new(),
                now: 0,
                logs: Vec::new(),
                notes: Vec::new(),
                log_name: "vimp.log".to_string(),
                ped_valid: false,
                speed: None,
                control_states: BTreeMap::new(),
                fault_controls: Vec::new(),
                control_calls: 0,
                last_control: None,
                disable_fail: HashSet::new(),
                disable_calls: Vec::new(),
                phone_tasks: VecDeque::new(),
                phone_task_calls: 0,
                put_results: VecDeque::new(),
                put_calls: Vec::new(),
                threads_list: Vec::new(),
            }
        }

        fn logs_with(&self, needle: &str) -> usize {
            self.logs.iter().filter(|l| l.contains(needle)).count()
        }
    }

    impl Host for Mock {
        fn load_real(&mut self) -> bool {
            self.load_calls += 1;
            self.load_real_ok
        }

        fn real_key_state(&mut self, vk: i32) -> i16 {
            *self.real.get(&vk).unwrap_or(&0)
        }

        fn tick_count(&mut self) -> u64 {
            self.tick
        }

        fn hide_button(&mut self, vk: i32, state: i16) -> bool {
            self.hide_calls.push((vk, state));
            self.hides.contains(&vk)
        }

        fn self_module(&mut self) -> u64 {
            self.self_mod
        }

        fn vicehook_module(&mut self) -> Option<u64> {
            self.vh
        }

        fn windows_dir(&mut self) -> String {
            self.win.clone()
        }

        fn process_modules(&mut self) -> Vec<(u64, String)> {
            self.module_scans += 1;
            self.modules.clone()
        }

        fn patch_imports(&mut self, module: u64) -> usize {
            self.patched.push(module);
            *self.patch_counts.get(&module).unwrap_or(&0)
        }

        fn restore_imports(&mut self, module: u64) {
            self.restored.push(module);
        }

        fn now_ms(&mut self) -> u64 {
            self.now
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn chat_note(&mut self, tag: &str, text: &str) {
            self.notes.push((tag.to_string(), text.to_string()));
        }

        fn log_name(&mut self) -> String {
            self.log_name.clone()
        }

        fn ped_valid(&mut self, me: u64) -> bool {
            me == ME && self.ped_valid
        }

        fn entity_speed(&mut self, me: u64) -> Option<f32> {
            if me == ME {
                self.speed
            } else {
                None
            }
        }

        fn control_state(&mut self, group: i32, action: u32) -> Option<(bool, bool)> {
            self.control_calls += 1;
            self.last_control = Some((group, action));
            if self.fault_controls.contains(&(group, action)) {
                return None;
            }
            Some(
                self.control_states
                    .get(&(group, action))
                    .copied()
                    .unwrap_or((false, false)),
            )
        }

        fn disable_control(&mut self, action: u32) -> bool {
            self.disable_calls.push(action);
            !self.disable_fail.contains(&action)
        }

        fn phone_task(&mut self, me: u64) -> Option<bool> {
            self.phone_task_calls += 1;
            if me != ME {
                return Some(false);
            }
            self.phone_tasks.pop_front().unwrap_or(Some(false))
        }

        fn put_away(&mut self, me: u64) -> bool {
            self.put_calls.push(me);
            self.put_results.pop_front().unwrap_or(true)
        }

        fn threads(&mut self) -> Vec<(u32, u32)> {
            self.threads_list.clone()
        }
    }

    #[test]
    fn keyfilter_hook_press_hide_and_look() {
        let mut host = Mock::new();
        host.modules = vec![
            (1, "self.dll".to_string()),
            (2, "ViceHook.dll".to_string()),
            (3, "C:\\Windows\\System32\\user32.dll".to_string()),
            (4, "C:\\Game\\game.exe".to_string()),
            (5, "C:\\Game\\layer.dll".to_string()),
        ];
        host.vh = Some(2);
        host.patch_counts.insert(4, 2);
        host.real.insert(i32::from(b'T'), 1);
        host.real.insert(0x77, 1);
        host.real.insert(VK_ESCAPE, 1);
        host.real.insert(2, 1);
        host.real.insert(0x26, 1);
        host.tick = 1000;

        let mut kf = Keyfilter::new();
        assert!(kf.press(&mut host, 0x26, K_PRESS_MS));
        assert_eq!(kf.entries, 2);
        assert_eq!(host.patched, vec![4, 5]);
        assert_eq!(kf.done, vec![3, 4, 5]);
        assert_eq!(host.module_scans, 1);
        assert_eq!(host.logs.len(), 1);
        assert!(host.logs[0].ends_with("2 import(s) of GetAsyncKeyState in game.exe"));
        assert_eq!(kf.press_vk, 0x26);
        assert_eq!(kf.press_until, 1150);
        assert_eq!(kf.hook(&mut host, 0x26), K_HELD_DOWN);

        host.tick = 1150;
        assert_eq!(kf.hook(&mut host, 0x26), 1);
        assert!(kf.press(&mut host, 0x26, K_PRESS_MS));
        assert_eq!(kf.press_until, 1300);
        host.tick = 1200;
        assert_eq!(kf.hook(&mut host, 0x26), K_HELD_DOWN);

        host.tick = 1000;
        kf.step(&mut host, &[i32::from(b'T')], true, 0);
        assert!(kf.hide[i32::from(b'T') as usize]);
        assert!(kf.any);
        assert_eq!(host.module_scans, 2);
        assert_eq!(kf.next_look, 2000);
        assert_eq!(kf.looks, 1);
        assert_eq!(kf.hook(&mut host, i32::from(b'T')), 0);
        assert_eq!(kf.kept, 1);

        kf.step(&mut host, &[i32::from(b'T')], false, 100);
        assert!(!kf.hide[i32::from(b'T') as usize]);
        assert!(!kf.any);
        assert_eq!(kf.hook(&mut host, i32::from(b'T')), 1);
        assert_eq!(kf.kept, 1);

        kf.extra.push(0x77);
        kf.step(&mut host, &[], false, 200);
        assert!(kf.hide[0x77]);
        assert!(kf.any);
        assert_eq!(kf.hook(&mut host, 0x77), 0);
        assert_eq!(kf.kept, 2);

        kf.extra.clear();
        host.tick = 100;
        kf.esc_hide_until = 200;
        kf.step(&mut host, &[], false, 300);
        assert!(kf.hide[VK_ESCAPE as usize]);
        assert!(kf.any);
        assert_eq!(kf.hook(&mut host, VK_ESCAPE), 0);
        host.tick = 200;
        kf.step(&mut host, &[], false, 400);
        assert!(!kf.hide[VK_ESCAPE as usize]);
        assert!(!kf.any);
        assert_eq!(kf.hook(&mut host, VK_ESCAPE), 1);

        host.hides.push(2);
        assert_eq!(kf.hook(&mut host, 2), 0);
        assert_eq!(host.hide_calls.iter().filter(|&&(vk, _)| vk == 2).count(), 1);
    }

    #[test]
    fn keyfilter_restore_and_look_cadence() {
        let mut host = Mock::new();
        host.modules = vec![(4, "C:\\Game\\game.exe".to_string())];
        host.patch_counts.insert(4, 1);
        let mut kf = Keyfilter::new();
        assert!(kf.press(&mut host, 0x26, K_PRESS_MS));
        kf.look(&mut host);
        assert_eq!(host.patched, vec![4]);
        kf.restore(&mut host);
        assert_eq!(host.restored, vec![4]);

        let mut host2 = Mock::new();
        host2.load_real_ok = false;
        let mut kf2 = Keyfilter::new();
        assert!(!kf2.press(&mut host2, 0x26, K_PRESS_MS));
        assert_eq!(host2.load_calls, 1);
        assert!(kf2.done.is_empty());
        kf2.restore(&mut host2);
        assert!(host2.restored.is_empty());
        assert_eq!(kf2.hook(&mut host2, i32::from(b'A')), 0);

        let mut host3 = Mock::new();
        let mut kf3 = Keyfilter::new();
        for i in 0..30u64 {
            kf3.step(&mut host3, &[], false, i * 2000);
        }
        assert_eq!(kf3.looks, 30);
        assert_eq!(host3.module_scans, 30);
        assert_eq!(kf3.next_look, 88000);
        assert_eq!(
            host3.logs_with("keys: no module of the game imports GetAsyncKeyState: phone_key cannot keep the key from it, nor a page the mouse's buttons"),
            1
        );
        kf3.step(&mut host3, &[], false, 87999);
        assert_eq!(kf3.looks, 30);
        kf3.step(&mut host3, &[], false, 88000);
        assert_eq!(kf3.looks, 31);
        assert_eq!(host3.module_scans, 31);

        let mut host4 = Mock::new();
        host4.modules = vec![(4, "C:\\Game\\game.exe".to_string())];
        host4.patch_counts.insert(4, 1);
        let mut kf4 = Keyfilter::new();
        for i in 0..30u64 {
            kf4.step(&mut host4, &[], false, i *2000);
        }
        assert_eq!(kf4.entries, 1);
        assert_eq!(host4.logs_with("keys: no module of the game imports GetAsyncKeyState"), 0);
        assert_eq!(host4.logs_with("1 import(s) of GetAsyncKeyState in game.exe"), 1);
    }

    #[test]
    fn config_parse_and_defaults() {
        let defaults = Config::default();
        assert_eq!(
            defaults,
            Config::from_ini(None, None, None)
        );
        assert_eq!(joaat_str("INPUT_PHONE"), K_DEFAULT_ACTION);
        assert!(defaults.phone_off);
        assert!(!defaults.phone_put_away);
        assert!(defaults.phone_action_on);
        assert_eq!(defaults.phone_action, K_DEFAULT_ACTION);
        assert_eq!(defaults.phone_keys, vec![i32::from(b'T')]);

        let off = Config::from_ini(
            Some("0"),
            Some("-1"),
            Some("T, F1,18,UP,space,bad,"),
        );
        assert!(!off.phone_off);
        assert!(!off.phone_put_away);
        assert!(!off.phone_action_on);
        assert_eq!(off.phone_action, K_DEFAULT_ACTION);
        assert_eq!(off.phone_keys, vec![0x54, 0x70, 18, 0x26]);

        let two = Config::from_ini(Some("2"), Some("0x123ABC"), Some(""));
        assert!(two.phone_off);
        assert!(two.phone_put_away);
        assert!(two.phone_action_on);
        assert_eq!(two.phone_action, 0x0012_3ABC);
        assert!(two.phone_keys.is_empty());

        let decimal = Config::from_ini(Some("1"), Some("72"), Some("none"));
        assert!(decimal.phone_action_on);
        assert_eq!(decimal.phone_action, 72);
        assert!(decimal.phone_keys.is_empty());

        let none = Config::from_ini(
            Some("1"),
            Some("none"),
            Some("F24,DOWN,LEFT,RIGHT,ENTER,CAPSLOCK,LALT,0,256,001"),
        );
        assert!(!none.phone_action_on);
        assert_eq!(none.phone_action, K_DEFAULT_ACTION);
        assert_eq!(
            none.phone_keys,
            vec![0x87, 0x28, 0x25, 0x27, 0x0D, 0x14, 0xA4, 0x30, 1]
        );

        assert_eq!(Config::from_ini(Some("1"), Some("0X10"), None).phone_action, 0x10);
        assert_eq!(Config::from_ini(Some("1"), Some("0xZZ"), None).phone_action, 0);
        assert_eq!(
            Config::from_ini(Some("1"), None, None).phone_action,
            joaat_str("INPUT_PHONE")
        );
    }

    #[test]
    fn command_and_probe_controls() {
        let mut host = Mock::new();
        host.now = 1000;
        let mut phone = Phone::new();
        phone.held[0][1] = true;
        assert!(phone.command(&mut host, "controls"));
        assert_eq!(phone.probe_until, 16000);
        assert!(!phone.held[0][1]);
        assert!(!phone.command(&mut host, "help"));
        assert!(!phone.command(&mut host, "/CONTROLS"));
        assert!(phone.command(&mut host, "/controls"));
        assert_eq!(
            host.logs_with("controls: listening for 15 s (IS_CONTROL_JUST_PRESSED and IS_CONTROL_PRESSED, groups 0-2, actions 0-511 and 12 of V's names)"),
            2
        );
        assert_eq!(host.notes.len(), 2);
        assert_eq!(
            host.notes[0],
            (
                "controls".to_string(),
                "15 s: walk a few steps, then open the phone; the numbers go to vimp.log".to_string()
            )
        );

        host.ped_valid = true;
        host.speed = Some(1.5);
        phone.probe_until = 5000;
        phone.probe_seen = 0;
        phone.probe_moved = false;
        host.control_states.insert((0, 5), (true, false));
        host.control_calls = 0;
        phone.probe(&mut host, ME, 1000);
        assert!(phone.probe_moved);
        assert_eq!(host.logs_with("controls: group 0 action 5 just pressed"), 1);
        assert_eq!(host.control_calls, K_GROUPS * (K_ACTIONS + K_NAME_COUNT));

        host.control_states.insert((0, 5), (false, true));
        phone.probe(&mut host, ME, 1100);
        assert_eq!(host.logs_with("controls: group 0 action 5 pressed (held)"), 1);
        phone.probe(&mut host, ME, 1200);
        assert_eq!(host.logs_with("controls: group 0 action 5 pressed (held)"), 1);

        host.control_states.insert((0, 5), (true, true));
        phone.probe(&mut host, ME, 1300);
        assert_eq!(host.logs_with("controls: group 0 action 5 just pressed"), 2);

        host.control_states.remove(&(0, 5));
        let hp = joaat_str("INPUT_PHONE");
        host.control_states.insert((2, hp), (false, true));
        phone.probe(&mut host, ME, 1400);
        assert_eq!(
            host.logs_with(&format!(
                "controls: group 2 action INPUT_PHONE (0x{:08X}) pressed (held)",
                hp
            )),
            1
        );
        phone.probe(&mut host, ME, 1500);
        assert_eq!(
            host.logs_with(&format!(
                "controls: group 2 action INPUT_PHONE (0x{:08X}) pressed (held)",
                hp
            )),
            1
        );

        host.fault_controls.push((1, hp));
        phone.probe(&mut host, ME, 1600);
        assert_ne!(phone.probe_until, 0);
        assert_eq!(host.logs_with("failed"), 0);

        phone.probe_until = 9000;
        host.fault_controls.clear();
        host.fault_controls.push((1, 3));
        host.logs.clear();
        let before_calls = host.control_calls;
        phone.probe(&mut host, ME, 2000);
        assert_eq!(phone.probe_until, 0);
        assert_eq!(
            host.logs_with("controls: IS_CONTROL_JUST_PRESSED / IS_CONTROL_PRESSED failed (group 1 action 3); stopped"),
            1
        );
        assert_eq!(host.last_control, Some((1, 3)));
        assert_eq!(host.control_calls - before_calls, K_ACTIONS + K_NAME_COUNT + 4);
        let after_calls = host.control_calls;
        phone.probe(&mut host, ME, 2100);
        assert_eq!(host.control_calls, after_calls);

        phone.probe_until = 3000;
        phone.probe_seen = 0;
        phone.probe_moved = true;
        host.logs.clear();
        phone.probe(&mut host, ME, 3000);
        assert_eq!(phone.probe_until, 0);
        assert_eq!(host.control_calls, after_calls);
        assert_eq!(
            host.logs,
            vec!["controls: done; NO action seen in 15 s, not even while our ped moved: these natives do not see the game's input from here (phone_action cannot be found this way)".to_string()]
        );

        phone.probe_until = 3000;
        phone.probe_moved = false;
        phone.probe_seen = 2;
        host.logs.clear();
        phone.probe(&mut host, ME, 3001);
        assert_eq!(host.logs, vec!["controls: done, 2 action(s) seen".to_string()]);

        phone.probe_until = 3000;
        phone.probe_seen = 0;
        phone.probe_moved = false;
        host.logs.clear();
        phone.probe(&mut host, ME, 3001);
        assert_eq!(
            host.logs,
            vec!["controls: done; no action seen, and our ped did not move (walk next time, to tell)".to_string()]
        );

        phone.probe_until = 5000;
        phone.probe_moved = false;
        host.ped_valid = false;
        host.speed = Some(9.0);
        phone.probe(&mut host, ME, 2000);
        assert!(!phone.probe_moved);
    }

    #[test]
    fn step_keys_actions_and_pause() {
        let mut host = Mock::new();
        let mut kf = Keyfilter::new();
        let mut phone = Phone::new();
        let mut cfg = Config::default();
        phone.step(&mut host, &mut kf, ME, 0, &mut cfg);
        assert_eq!(
            host.logs,
            vec![
                "phone: keys kept from the game (phone_key): 0x54".to_string(),
                "phone: action 0x4CF871D0 disabled every frame (phone_action)".to_string()
            ]
        );
        assert_eq!(host.disable_calls, vec![K_DEFAULT_ACTION]);
        assert!(kf.hide[i32::from(b'T') as usize]);

        phone.step(&mut host, &mut kf, ME, 100, &mut cfg);
        assert_eq!(host.logs.len(), 2);
        assert_eq!(host.disable_calls, vec![K_DEFAULT_ACTION, K_DEFAULT_ACTION]);

        cfg.phone_off = false;
        phone.step(&mut host, &mut kf, ME, 200, &mut cfg);
        assert_eq!(host.logs.len(), 4);
        assert_eq!(
            host.logs[2],
            "phone: phone_key reaches the game again (disable_phone=0)"
        );
        assert_eq!(host.logs[3], "phone: not disabled (disable_phone=0)");
        assert_eq!(host.disable_calls.len(), 2);
        assert!(!kf.hide[i32::from(b'T') as usize]);

        phone.step(&mut host, &mut kf, ME, 300, &mut cfg);
        assert_eq!(host.logs.len(), 4);
        assert_eq!(host.disable_calls.len(), 2);

        cfg.phone_off = true;
        cfg.phone_action_on = false;
        cfg.phone_keys.clear();
        phone.step(&mut host, &mut kf, ME, 400, &mut cfg);
        assert_eq!(host.logs.len(), 5);
        assert_eq!(
            host.logs[4],
            "phone: disable_phone=1 but neither phone_key nor phone_action is set: nothing disabled"
        );
        assert_eq!(host.disable_calls.len(), 2);
        phone.step(&mut host, &mut kf, ME, 500, &mut cfg);
        assert_eq!(host.logs.len(), 5);
        assert_eq!(host.disable_calls.len(), 2);

        cfg.phone_action_on = true;
        cfg.phone_action = 0xDEAD_BEEF;
        cfg.phone_keys = vec![i32::from(b'A')];
        host.disable_fail.insert(0xDEAD_BEEF);
        phone.step(&mut host, &mut kf, ME, 600, &mut cfg);
        assert_eq!(host.logs.len(), 7);
        assert_eq!(
            host.logs[5],
            "phone: keys kept from the game (phone_key): 0x41"
        );
        assert_eq!(
            host.logs[6],
            "phone: DISABLE_CONTROL_ACTION failed; phone_action is left alone"
        );
        assert!(!cfg.phone_action_on);
        assert_eq!(host.disable_calls.last(), Some(&0xDEAD_BEEF));
        let calls = host.disable_calls.len();
        phone.step(&mut host, &mut kf, ME, 700, &mut cfg);
        assert_eq!(host.disable_calls.len(), calls);
        assert_eq!(host.logs.len(), 7);

        cfg.phone_action_on = true;
        cfg.phone_action = 0x1122_3344;
        phone.step(&mut host, &mut kf, ME, 800, &mut cfg);
        assert_eq!(
            host.logs.last().unwrap(),
            "phone: action 0x11223344 disabled every frame (phone_action)"
        );
        assert_eq!(host.disable_calls.last(), Some(&0x1122_3344));

        let mut host2 = Mock::new();
        let mut kf2 = Keyfilter::new();
        let mut phone2 = Phone::new();
        let mut cfg2 = Config {
            phone_keys: vec![i32::from(b'T'), 0x70, 0x0D],
            phone_action_on: false,
            ..Config::default()
        };
        phone2.step(&mut host2, &mut kf2, ME, 0, &mut cfg2);
        assert_eq!(
            host2.logs_with("phone: keys kept from the game (phone_key): 0x54 0x70 0x0D"),
            1
        );

        let mut host3 = Mock::new();
        let mut kf3 = Keyfilter::new();
        let mut phone3 = Phone::new();
        let mut cfg3 = Config {
            phone_off: false,
            phone_action_on: false,
            phone_keys: Vec::new(),
            ..Config::default()
        };
        kf3.kept = 199;
        phone3.step(&mut host3, &mut kf3, ME, 0, &mut cfg3);
        assert_eq!(host3.logs_with("while down"), 0);
        assert_eq!(phone3.kept_said, 199);
        kf3.kept = 200;
        phone3.step(&mut host3, &mut kf3, ME, 100, &mut cfg3);
        assert_eq!(
            host3.logs_with("phone: the game asked for a phone_key while down 200 times"),
            1
        );
        assert_eq!(phone3.kept_said, 200);
        kf3.kept = 399;
        phone3.step(&mut host3, &mut kf3, ME, 200, &mut cfg3);
        assert_eq!(host3.logs_with("while down"), 1);
        assert_eq!(phone3.kept_said, 399);
        kf3.kept = 400;
        phone3.step(&mut host3, &mut kf3, ME, 300, &mut cfg3);
        assert_eq!(
            host3.logs_with("phone: the game asked for a phone_key while down 400 times"),
            1
        );

        let mut host4 = Mock::new();
        host4.tick = 500;
        host4
            .disable_fail
            .insert(joaat_str("INPUT_FRONTEND_PAUSE_ALTERNATE"));
        let mut kf4 = Keyfilter::new();
        let mut phone4 = Phone::new();
        let mut cfg4 = Config::default();
        kf4.esc_hide_until = 1000;
        phone4.step(&mut host4, &mut kf4, ME, 0, &mut cfg4);
        assert_eq!(
            host4.disable_calls,
            vec![
                joaat_str("INPUT_FRONTEND_PAUSE"),
                joaat_str("INPUT_FRONTEND_PAUSE_ALTERNATE"),
                cfg4.phone_action
            ]
        );
        assert!(phone4.pause_broken);
        assert_eq!(
            host4.logs_with("pause: DISABLE_CONTROL_ACTION faulted (guarded): the pad's pause is not kept from the game"),
            1
        );
        let calls_before = host4.disable_calls.len();
        phone4.step(&mut host4, &mut kf4, ME, 100, &mut cfg4);
        assert_eq!(host4.disable_calls.len(), calls_before + 1);
        assert_eq!(host4.disable_calls.last(), Some(&cfg4.phone_action));
        assert_eq!(host4.logs_with("pause: DISABLE_CONTROL_ACTION faulted"), 1);

        let mut host5 = Mock::new();
        host5.tick = 10;
        let mut kf5 = Keyfilter::new();
        let mut phone5 = Phone::new();
        let mut cfg5 = Config::default();
        kf5.esc_hide_until = 1000;
        phone5.step(&mut host5, &mut kf5, ME, 0, &mut cfg5);
        assert_eq!(
            host5.disable_calls[0..2],
            [
                joaat_str("INPUT_FRONTEND_PAUSE"),
                joaat_str("INPUT_FRONTEND_PAUSE_ALTERNATE")
            ]
        );
        assert!(!phone5.pause_broken);
        assert_eq!(host5.logs_with("pause: DISABLE_CONTROL_ACTION faulted"), 0);
        assert!(kf5.hide[VK_ESCAPE as usize]);

        host5.tick = 1000;
        host5.disable_calls.clear();
        phone5.step(&mut host5, &mut kf5, ME, 200, &mut cfg5);
        assert_eq!(host5.disable_calls, vec![cfg5.phone_action]);
        assert!(!kf5.hide[VK_ESCAPE as usize]);

        let mut host6 = Mock::new();
        host6.ped_valid = true;
        let mut kf6 = Keyfilter::new();
        let mut phone6 = Phone::new();
        let mut cfg6 = Config::default();
        phone6.broken = true;
        phone6.step(&mut host6, &mut kf6, ME, 0, &mut cfg6);
        assert_eq!(host6.logs.len(), 1);
        assert!(host6.logs[0].starts_with("phone: keys kept"));
        assert!(host6.disable_calls.is_empty());
        assert_eq!(host6.phone_task_calls, 0);
    }

    #[test]
    fn task_monitor_cadence_put_away_and_threads() {
        let mut host = Mock::new();
        host.ped_valid = true;
        host.threads_list = vec![(7, 0xABCD), (9, 0x1)];
        host.phone_tasks
            .extend([Some(true), Some(true), Some(true), Some(true), Some(true)]);
        host.put_results.extend([true, false]);
        let mut kf = Keyfilter::new();
        let mut phone = Phone::new();
        let mut cfg = Config {
            phone_off: true,
            phone_action_on: false,
            phone_keys: Vec::new(),
            ..Config::default()
        };
        phone.step(&mut host, &mut kf, ME, 1000, &mut cfg);
        assert_eq!(host.phone_task_calls, 1);
        assert_eq!(phone.last_task_check, 1000);
        assert!(phone.in_task);
        assert_eq!(
            host.logs_with("phone: our ped took out the phone (scripts now: 0000ABCD:7 00000001:9)"),
            1
        );
        assert!(host.put_calls.is_empty());

        phone.step(&mut host, &mut kf, ME, 1249, &mut cfg);
        assert_eq!(host.phone_task_calls, 1);
        phone.step(&mut host, &mut kf, ME, 1250, &mut cfg);
        assert_eq!(host.phone_task_calls, 2);
        assert_eq!(phone.last_task_check, 1250);

        cfg.phone_put_away = true;
        phone.step(&mut host, &mut kf, ME, 1349, &mut cfg);
        assert_eq!(host.phone_task_calls, 2);
        phone.step(&mut host, &mut kf, ME, 1350, &mut cfg);
        assert_eq!(host.phone_task_calls, 3);
        assert_eq!(host.put_calls, vec![ME]);
        assert_eq!(phone.last_put, 1350);
        assert_eq!(
            host.logs_with("phone: put away by VI:MP (CLEAR_PED_SECONDARY_TASK, disable_phone=2)"),
            1
        );

        phone.step(&mut host, &mut kf, ME, 1450, &mut cfg);
        assert_eq!(host.phone_task_calls, 4);
        assert_eq!(host.put_calls.len(), 1);

        phone.step(&mut host, &mut kf, ME, 1850, &mut cfg);
        assert_eq!(host.phone_task_calls, 5);
        assert_eq!(host.put_calls, vec![ME, ME]);
        assert!(phone.put_broken);
        assert_eq!(
            host.logs_with("phone: CLEAR_PED_SECONDARY_TASK failed; the phone is no longer put away"),
            1
        );

        phone.step(&mut host, &mut kf, ME, 2350, &mut cfg);
        assert_eq!(host.phone_task_calls, 6);
        assert_eq!(
            host.logs_with("phone: our ped put away the phone (scripts now: 0000ABCD:7 00000001:9)"),
            1
        );
        assert_eq!(host.put_calls.len(), 2);

        host.threads_list.clear();
        host.phone_tasks.push_back(Some(true));
        phone.step(&mut host, &mut kf, ME, 2450, &mut cfg);
        assert_eq!(host.phone_task_calls, 7);
        assert_eq!(
            host.logs_with("phone: our ped took out the phone (scripts now: -)"),
            1
        );
        assert_eq!(host.put_calls.len(), 2);

        let mut host2 = Mock::new();
        host2.ped_valid = true;
        host2.phone_tasks.push_back(None);
        let mut kf2 = Keyfilter::new();
        let mut phone2 = Phone::new();
        let mut cfg2 = Config {
            phone_action_on: false,
            phone_keys: Vec::new(),
            ..Config::default()
        };
        phone2.step(&mut host2, &mut kf2, ME, 1000, &mut cfg2);
        assert_eq!(host2.phone_task_calls, 1);
        assert_eq!(
            host2.logs_with("phone: IS_PED_RUNNING_MOBILE_PHONE_TASK failed; no longer watched"),
            1
        );
        assert_eq!(phone2.last_task_check, u64::MAX >> 1);
        assert!(host2.put_calls.is_empty());

        let mut host3 = Mock::new();
        host3.ped_valid = true;
        host3.phone_tasks.extend([Some(true), Some(true), Some(true)]);
        let mut kf3 = Keyfilter::new();
        let mut phone3 = Phone::new();
        let mut cfg3 = Config {
            phone_off: false,
            phone_put_away: true,
            phone_action_on: false,
            phone_keys: Vec::new(),
            ..Config::default()
        };
        phone3.step(&mut host3, &mut kf3, ME, 100, &mut cfg3);
        assert_eq!(host3.phone_task_calls, 0);
        phone3.step(&mut host3, &mut kf3, ME, 249, &mut cfg3);
        assert_eq!(host3.phone_task_calls, 0);
        phone3.step(&mut host3, &mut kf3, ME, 250, &mut cfg3);
        assert_eq!(host3.phone_task_calls, 1);
        assert!(phone3.in_task);
        assert_eq!(
            host3.logs_with("phone: our ped took out the phone (scripts now: -)"),
            1
        );
        phone3.step(&mut host3, &mut kf3, ME, 251, &mut cfg3);
        assert_eq!(host3.phone_task_calls, 1);
        phone3.step(&mut host3, &mut kf3, ME, 500, &mut cfg3);
        assert_eq!(host3.phone_task_calls, 2);
        assert!(host3.put_calls.is_empty());

        let mut host4 = Mock::new();
        host4.ped_valid = true;
        host4.phone_tasks.push_back(Some(true));
        let mut kf4 = Keyfilter::new();
        let mut phone4 = Phone::new();
        let mut cfg4 = Config {
            phone_action_on: false,
            phone_keys: Vec::new(),
            ..Config::default()
        };
        phone4.step(&mut host4, &mut kf4, ME, 100, &mut cfg4);
        assert_eq!(host4.phone_task_calls, 0);
        phone4.step(&mut host4, &mut kf4, ME, 249, &mut cfg4);
        assert_eq!(host4.phone_task_calls, 0);
        phone4.step(&mut host4, &mut kf4, ME, 250, &mut cfg4);
        assert_eq!(host4.phone_task_calls, 1);
        assert!(phone4.in_task);
        assert_eq!(
            host4.logs_with("phone: our ped took out the phone (scripts now: -)"),
            1
        );

        let mut host5 = Mock::new();
        host5.ped_valid = false;
        host5.phone_tasks.push_back(Some(true));
        let mut kf5 = Keyfilter::new();
        let mut phone5 = Phone::new();
        let mut cfg5 = Config {
            phone_action_on: false,
            phone_keys: Vec::new(),
            ..Config::default()
        };
        phone5.step(&mut host5, &mut kf5, ME, 100000, &mut cfg5);
        assert_eq!(host5.phone_task_calls, 0);
        assert_eq!(phone5.last_task_check, 0);
        assert_eq!(host5.logs_with("phone: our ped"), 0);
    }
}
