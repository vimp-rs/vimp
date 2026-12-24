pub const K_SCALES: u32 = 0x6DD88F0;
pub const K_FINAL: u32 = 0x6DF5B80;
pub const K_SET_SCALE: u32 = 0x3E957B0;
pub const K_SET_SCALE_BYTES: [u8; 16] = [
    0x48, 0x83, 0xEC, 0x18, 0xC5, 0xF8, 0x29, 0x34, 0x24, 0x80, 0x3D, 0xB8, 0x2A, 0xA6, 0x05, 0x00,
];

pub const K_GET_CIN_DIR: u32 = 0x4E761D0;
pub const K_CIN_DIR_PTR: u32 = 0x98C1478;
pub const K_CTX_UPDATE: u32 = 0x5069930;
pub const K_GET_CIN_DIR_BYTES: [u8; 8] = [0x48, 0x8B, 0x05, 0xA1, 0xB2, 0xA4, 0x04, 0xC3];
pub const K_CTX_UPDATE_BYTES: [u8; 16] = [
    0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89, 0xCE, 0x8A, 0x49, 0x34, 0x89, 0xD5,
];
pub const K_IDLE_CTX_HASH: u32 = 0x37B019E7;
pub const K_VEHICLE_CTX_HASH: u32 = 0x5B5279AC;
pub const K_MAX_CIN_CTX: u32 = 64;
pub const K_CIN_NEVER_ACTIVE: u64 = 0x1000_0001;

pub const K_BUTTON_COUNT: usize = 3;
pub const K_BUTTONS: [&str; K_BUTTON_COUNT] = [
    "INPUT_SPECIAL_ABILITY",
    "INPUT_SPECIAL_ABILITY_PC",
    "INPUT_SPECIAL_ABILITY_SECONDARY",
];

pub const K_KEYS: [(i32, &str); 10] = [
    (0x14, "CapsLock"),
    (0x09, "Tab"),
    (0x10, "Shift"),
    (0x11, "Ctrl"),
    (0x12, "Alt"),
    (0x51, "Q"),
    (0x45, "E"),
    (0x02, "RightMouse"),
    (0x01, "LeftMouse"),
    (0x56, "V"),
];

pub trait Host {
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn game_base(&mut self) -> u64;
    fn bytes_match(&mut self, addr: u64, expected: &[u8]) -> bool;
    fn read_u32(&mut self, addr: u64) -> Option<u32>;
    fn read_u64(&mut self, addr: u64) -> Option<u64>;
    fn write_u64(&mut self, addr: u64, value: u64) -> bool;
    fn read_f32(&mut self, addr: u64) -> Option<f32>;
    fn write_f32(&mut self, addr: u64, value: f32) -> bool;
    fn control_pressed(&mut self, pad: i32, control: u32) -> Option<bool>;
    fn disable_control_action(&mut self, group: i32, control: u32) -> bool;
    fn key_down(&mut self, vk: i32) -> bool;
    fn ability_state(&mut self, ped: u64, slot: i32) -> Option<(bool, bool)>;
    fn disable_special_ability(&mut self, ped: u64, slot: i32) -> bool;
    fn set_time_scale(&mut self, value: f32) -> bool;
    fn log(&mut self, line: &str);
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cond {
    pub ctx: u64,
    pub cond: u64,
    pub hold: bool,
}

#[derive(Debug, Clone)]
pub struct State {
    pub mem: i32,
    pub cin_mem: i32,
    pub scales: u64,
    pub fin: u64,
    pub cin_dir_slot: u64,
    pub conds: Vec<Cond>,
    pub cond_count: u32,
    pub cond_held: u32,
    pub cin_logged: bool,
    pub cin_broken: bool,
    pub allow_idle_cam: bool,
    pub idle_cam_owner: String,
    pub last_ability: u64,
    pub ability_broken: bool,
    pub time_broken: bool,
    pub slow: bool,
    pub lines: u32,
    pub slots_said: i32,
    pub blocked: u32,
    pub buttons_broken: bool,
    pub caps_was: bool,
    pub caps_said: i32,
    pub buttons: [u32; K_BUTTON_COUNT],
}

impl Default for State {
    fn default() -> Self {
        State {
            mem: 0,
            cin_mem: 0,
            scales: 0,
            fin: 0,
            cin_dir_slot: 0,
            conds: Vec::new(),
            cond_count: 0,
            cond_held: 0,
            cin_logged: false,
            cin_broken: false,
            allow_idle_cam: false,
            idle_cam_owner: String::new(),
            last_ability: 0,
            ability_broken: false,
            time_broken: false,
            slow: false,
            lines: 0,
            slots_said: -1,
            blocked: 0,
            buttons_broken: false,
            caps_was: false,
            caps_said: 0,
            buttons: [0; K_BUTTON_COUNT],
        }
    }
}

impl State {
    pub fn new() -> Self {
        State::default()
    }

    pub fn set_idle_cam_enabled(&mut self, resource: &str, enabled: bool) {
        self.allow_idle_cam = enabled;
        self.idle_cam_owner = if enabled {
            resource.to_string()
        } else {
            String::new()
        };
    }

    pub fn is_idle_cam_enabled(&self) -> bool {
        self.allow_idle_cam
    }

    pub fn resource_stopped(&mut self, resource: &str) {
        if self.allow_idle_cam && self.idle_cam_owner == resource {
            self.set_idle_cam_enabled(resource, false);
        }
    }

    pub fn restore_cinematics<H: Host>(&mut self, host: &mut H) {
        if self.cin_mem == 1 {
            self.guarded_sync_cinematic_contexts(host, false, true);
        }
    }

    fn say<H: Host>(&mut self, host: &mut H, text: &str) {
        if self.lines >= 60 {
            return;
        }
        self.lines += 1;
        let suffix = if self.lines == 60 {
            " (last slowmo line)"
        } else {
            ""
        };
        host.log(&format!("slowmo: {}{}", text, suffix));
    }

    fn keys_down<H: Host>(&self, host: &mut H) -> String {
        let mut s = String::new();
        for (vk, name) in K_KEYS {
            if host.key_down(vk) {
                if !s.is_empty() {
                    s.push('+');
                }
                s.push_str(name);
            }
        }
        if s.is_empty() {
            "none".to_string()
        } else {
            s
        }
    }

    pub fn guarded_sync_cinematic_contexts<H: Host>(
        &mut self,
        host: &mut H,
        allow_idle: bool,
        restore: bool,
    ) -> bool {
        let mut now: Vec<Cond> = Vec::new();
        let dir = if self.cin_dir_slot != 0 {
            match host.read_u64(self.cin_dir_slot) {
                Some(v) => v,
                None => return false,
            }
        } else {
            0
        };
        let (count, arr) = if dir != 0 {
            let Some(count) = host.read_u32(dir + 0x27C) else {
                return false;
            };
            let Some(arr) = host.read_u64(dir + 0x280) else {
                return false;
            };
            (count, arr)
        } else {
            (0, 0)
        };
        if arr != 0 && count <= K_MAX_CIN_CTX {
            for i in 0..count as u64 {
                let Some(ctx) = host.read_u64(arr + i * 8) else {
                    return false;
                };
                if ctx == 0 {
                    continue;
                }
                let Some(meta) = host.read_u64(ctx) else {
                    return false;
                };
                if meta == 0 {
                    continue;
                }
                let Some(hash) = host.read_u32(meta) else {
                    return false;
                };
                let Some(mut cond) = host.read_u64(ctx + 0x28) else {
                    return false;
                };
                if cond == K_CIN_NEVER_ACTIVE {
                    cond = 0;
                    for j in 0..self.conds.len() {
                        if self.conds[j].ctx == ctx {
                            cond = self.conds[j].cond;
                        }
                    }
                }
                if cond == 0 {
                    continue;
                }
                let hold =
                    !restore && hash != K_VEHICLE_CTX_HASH && !(hash == K_IDLE_CTX_HASH && allow_idle);
                now.push(Cond { ctx, cond, hold });
            }
        }
        let held = now.iter().filter(|c| c.hold).count() as u32;
        self.conds = now.clone();
        self.cond_count = now.len() as u32;
        self.cond_held = held;
        for c in &now {
            let want = if c.hold { K_CIN_NEVER_ACTIVE } else { c.cond };
            match host.read_u64(c.ctx + 0x28) {
                Some(cur) if cur == want => {}
                Some(_) => {
                    if !host.write_u64(c.ctx + 0x28, want) {
                        return false;
                    }
                }
                None => return false,
            }
        }
        true
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if !host.entity_exists(me) {
            return;
        }
        if self.mem == 0 {
            let base = host.game_base();
            let ok = base != 0 && host.bytes_match(base + K_SET_SCALE as u64, &K_SET_SCALE_BYTES);
            self.mem = if ok {
                self.scales = base + K_SCALES as u64;
                self.fin = base + K_FINAL as u64;
                1
            } else {
                -1
            };
            let text = format!(
                "block_slowmo on: special abilities disabled{}",
                if self.mem == 1 {
                    ", the world's speed held at 1"
                } else {
                    " (another build: the time scales are not read)"
                }
            );
            self.say(host, &text);
        }
        if self.cin_mem == 0 {
            let base = host.game_base();
            let ok = base != 0
                && host.bytes_match(base + K_GET_CIN_DIR as u64, &K_GET_CIN_DIR_BYTES)
                && host.bytes_match(base + K_CTX_UPDATE as u64, &K_CTX_UPDATE_BYTES);
            self.cin_mem = if ok { 1 } else { -1 };
            if self.cin_mem == 1 {
                self.cin_dir_slot = base + K_CIN_DIR_PTR as u64;
            } else {
                self.say(host, "cinematic contexts not patched (another build)");
            }
        }
        if self.cin_mem == 1 && !self.cin_broken {
            let allow = self.allow_idle_cam;
            if !self.guarded_sync_cinematic_contexts(host, allow, false) {
                self.cin_broken = true;
                self.say(host, "cinematic contexts could not be updated; left alone from now on");
            } else if !self.cin_logged && self.cond_held > 0 {
                self.cin_logged = true;
                let text = format!(
                    "cinematic cameras: {} held off (idle camera {})",
                    self.cond_held,
                    if self.allow_idle_cam { "on" } else { "off" }
                );
                self.say(host, &text);
            }
        }
        if !self.buttons_broken {
            if self.buttons[0] == 0 {
                for i in 0..K_BUTTON_COUNT {
                    self.buttons[i] = crate::natives::joaat_str(K_BUTTONS[i]);
                }
            }
            let mut pressed = 0i32;
            let mut ok = true;
            for i in 0..K_BUTTON_COUNT {
                match host.control_pressed(0, self.buttons[i]) {
                    Some(true) => pressed |= 1 << i,
                    Some(false) => {}
                    None => {
                        ok = false;
                        break;
                    }
                }
                for group in 0..3 {
                    if !host.disable_control_action(group, self.buttons[i]) {
                        ok = false;
                        break;
                    }
                }
                if !ok {
                    break;
                }
            }
            if !ok {
                self.buttons_broken = true;
                self.say(
                    host,
                    "IS_CONTROL_PRESSED / DISABLE_CONTROL_ACTION failed (guarded): the ability's buttons are left alone",
                );
            }
            let caps = host.key_down(0x14);
            if caps && !self.caps_was && self.caps_said < 10 {
                self.caps_said += 1;
                let text = format!(
                    "Caps Lock down: the game read {}{}{}{} (disabled)",
                    if pressed != 0 { "" } else { "none of the ability's buttons" },
                    if pressed & 1 != 0 { "INPUT_SPECIAL_ABILITY " } else { "" },
                    if pressed & 2 != 0 { "INPUT_SPECIAL_ABILITY_PC " } else { "" },
                    if pressed & 4 != 0 { "INPUT_SPECIAL_ABILITY_SECONDARY" } else { "" }
                );
                self.say(host, &text);
            }
            self.caps_was = caps;
        }
        if !self.ability_broken {
            let full = now.wrapping_sub(self.last_ability) >= 500;
            if full {
                self.last_ability = now;
            }
            let mut slots = 0i32;
            let mut active = 0i32;
            for s in 0..2i32 {
                let state = host.ability_state(me, s);
                match state {
                    None => {
                        self.ability_broken = true;
                        let text = format!(
                            "the special ability natives failed (guarded), slot {}; left alone from now on",
                            s
                        );
                        self.say(host, &text);
                        break;
                    }
                    Some((en, act)) => {
                        if act && !host.disable_special_ability(me, s) {
                            self.ability_broken = true;
                            let text = format!(
                                "the special ability natives failed (guarded), slot {}; left alone from now on",
                                s
                            );
                            self.say(host, &text);
                            break;
                        }
                        if en {
                            slots |= 1 << s;
                        }
                        if act {
                            active |= 1 << s;
                        }
                    }
                }
            }
            if full && slots != self.slots_said {
                self.slots_said = slots;
                let text = format!(
                    "ability slots enabled before we disabled them: {}{}",
                    slots,
                    if slots != 0 { "" } else { " (none)" }
                );
                self.say(host, &text);
            }
            if active != 0 {
                let keys = self.keys_down(host);
                let text = format!(
                    "ability active (slots {}): ended this frame; keys down: {}",
                    active, keys
                );
                self.say(host, &text);
            }
        }
        if self.mem != 1 || self.time_broken {
            return;
        }
        let mut sc = [0f32; 7];
        let mut fin = 1.0f32;
        let mut ok = true;
        for i in 0..7 {
            match host.read_f32(self.scales + i as u64 * 4) {
                Some(v) => sc[i] = v,
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            match host.read_f32(self.fin) {
                Some(v) => fin = v,
                None => ok = false,
            }
        }
        if !ok {
            self.time_broken = true;
            self.say(host, "the time scales could not be read; left alone from now on");
            return;
        }
        let slow = fin < 0.95;
        if !slow {
            if self.slow {
                let text = format!("speed back to {:.2}", fin);
                self.say(host, &text);
            }
            self.slow = false;
            return;
        }
        let mut mask = 0u32;
        for i in 0..7 {
            if sc[i] < 0.999 {
                mask |= 1 << i;
            }
        }
        if !self.slow {
            self.blocked = self.blocked.wrapping_add(1);
            let keys = self.keys_down(host);
            let text = format!(
                "the world slowed to {:.2} (scales {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2}): set back to 1 ({} so far); keys down: {}",
                fin, sc[0], sc[1], sc[2], sc[3], sc[4], sc[5], sc[6], self.blocked, keys
            );
            self.say(host, &text);
        }
        self.slow = true;
        let mut reset_ok = true;
        for i in 0..7 {
            if mask & (1 << i) != 0 {
                if !host.write_f32(self.scales + i as u64 * 4, 1.0) {
                    reset_ok = false;
                    break;
                }
            }
        }
        if reset_ok && !host.set_time_scale(1.0) {
            reset_ok = false;
        }
        if !reset_ok {
            self.time_broken = true;
            self.say(host, "setting the time scales back failed; left alone from now on");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const BASE: u64 = 0x1000_0000;
    const ME: u64 = 0x2000_0000;
    const DIR: u64 = 0x4000_0000;
    const ARR: u64 = 0x4100_0000;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        exists: bool,
        controls_down: Vec<u32>,
        disabled_controls: Vec<(i32, u32)>,
        control_reads: usize,
        fail_control_read_at: Option<usize>,
        fail_disable_at: Option<usize>,
        keys: Vec<i32>,
        abilities: [Option<(bool, bool)>; 2],
        disabled_abilities: Vec<i32>,
        fail_disable_ability: bool,
        set_time_scale_calls: Vec<f32>,
        set_time_scale_ok: bool,
        read_fault: Option<(u64, u64)>,
        write_fault: Option<(u64, u64)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                mem: BTreeMap::new(),
                exists: true,
                controls_down: Vec::new(),
                disabled_controls: Vec::new(),
                control_reads: 0,
                fail_control_read_at: None,
                fail_disable_at: None,
                keys: Vec::new(),
                abilities: [Some((false, false)), Some((false, false))],
                disabled_abilities: Vec::new(),
                fail_disable_ability: false,
                set_time_scale_calls: Vec::new(),
                set_time_scale_ok: true,
                read_fault: None,
                write_fault: None,
                logs: Vec::new(),
            }
        }

        fn write_bytes(&mut self, addr: u64, bytes: &[u8]) {
            for (i, &b) in bytes.iter().enumerate() {
                self.mem.insert(addr + i as u64, b);
            }
        }

        fn write_u32(&mut self, addr: u64, v: u32) {
            self.write_bytes(addr, &v.to_le_bytes());
        }

        fn write_u64(&mut self, addr: u64, v: u64) {
            self.write_bytes(addr, &v.to_le_bytes());
        }

        fn write_f32(&mut self, addr: u64, v: f32) {
            self.write_bytes(addr, &v.to_le_bytes());
        }

        fn read_u64_direct(&self, addr: u64) -> u64 {
            let mut b = [0u8; 8];
            for i in 0..8 {
                b[i] = self.mem.get(&(addr + i as u64)).copied().unwrap_or(0);
            }
            u64::from_le_bytes(b)
        }

        fn read_f32_direct(&self, addr: u64) -> f32 {
            let mut b = [0u8; 4];
            for i in 0..4 {
                b[i] = self.mem.get(&(addr + i as u64)).copied().unwrap_or(0);
            }
            f32::from_le_bytes(b)
        }

        fn install_supported(&mut self) {
            self.write_bytes(BASE + K_SET_SCALE as u64, &K_SET_SCALE_BYTES);
            self.write_bytes(BASE + K_GET_CIN_DIR as u64, &K_GET_CIN_DIR_BYTES);
            self.write_bytes(BASE + K_CTX_UPDATE as u64, &K_CTX_UPDATE_BYTES);
            for i in 0..7u64 {
                self.write_f32(BASE + K_SCALES as u64 + i * 4, 1.0);
            }
            self.write_f32(BASE + K_FINAL as u64, 1.0);
        }

        fn install_context(&mut self, slot: u64, ctx: u64, hash: u32, cond: u64) {
            let meta = 0x6000_0000 + slot * 0x1000;
            self.write_u32(meta, hash);
            self.write_u64(ctx, meta);
            self.write_u64(ctx + 0x28, cond);
            self.write_u64(ARR + slot * 8, ctx);
        }

        fn install_director(&mut self, count: u32) {
            self.write_u64(BASE + K_CIN_DIR_PTR as u64, DIR);
            self.write_u32(DIR + 0x27C, count);
            self.write_u64(DIR + 0x280, ARR);
        }

        fn logs_with(&self, needle: &str) -> usize {
            self.logs.iter().filter(|l| l.contains(needle)).count()
        }

        fn set_scales(&mut self, sc: [f32; 7], fin: f32) {
            for i in 0..7 {
                self.write_f32(BASE + K_SCALES as u64 + i as u64 * 4, sc[i]);
            }
            self.write_f32(BASE + K_FINAL as u64, fin);
        }
    }

    impl Host for Mock {
        fn entity_exists(&mut self, entity: u64) -> bool {
            self.exists && entity == ME
        }

        fn game_base(&mut self) -> u64 {
            BASE
        }

        fn bytes_match(&mut self, addr: u64, expected: &[u8]) -> bool {
            if let Some((lo, hi)) = self.read_fault {
                if addr < hi && addr + expected.len() as u64 > lo {
                    return false;
                }
            }
            (0..expected.len()).all(|i| {
                let b = self.mem.get(&(addr + i as u64)).copied().unwrap_or(0);
                b == expected[i]
            })
        }

        fn read_u32(&mut self, addr: u64) -> Option<u32> {
            if let Some((lo, hi)) = self.read_fault {
                if addr >= lo && addr < hi {
                    return None;
                }
            }
            let mut b = [0u8; 4];
            for i in 0..4 {
                b[i] = self.mem.get(&(addr + i as u64)).copied().unwrap_or(0);
            }
            Some(u32::from_le_bytes(b))
        }

        fn read_u64(&mut self, addr: u64) -> Option<u64> {
            if let Some((lo, hi)) = self.read_fault {
                if addr < hi && addr + 8 > lo {
                    return None;
                }
            }
            let mut b = [0u8; 8];
            for i in 0..8 {
                b[i] = self.mem.get(&(addr + i as u64)).copied().unwrap_or(0);
            }
            Some(u64::from_le_bytes(b))
        }

        fn write_u64(&mut self, addr: u64, value: u64) -> bool {
            if let Some((lo, hi)) = self.write_fault {
                if addr < hi && addr + 8 > lo {
                    return false;
                }
            }
            self.write_bytes(addr, &value.to_le_bytes());
            true
        }

        fn read_f32(&mut self, addr: u64) -> Option<f32> {
            if let Some((lo, hi)) = self.read_fault {
                if addr >= lo && addr < hi {
                    return None;
                }
            }
            let mut b = [0u8; 4];
            for i in 0..4 {
                b[i] = self.mem.get(&(addr + i as u64)).copied().unwrap_or(0);
            }
            Some(f32::from_le_bytes(b))
        }

        fn write_f32(&mut self, addr: u64, value: f32) -> bool {
            if let Some((lo, hi)) = self.write_fault {
                if addr >= lo && addr < hi {
                    return false;
                }
            }
            self.write_bytes(addr, &value.to_le_bytes());
            true
        }

        fn control_pressed(&mut self, pad: i32, control: u32) -> Option<bool> {
            assert_eq!(pad, 0);
            self.control_reads += 1;
            if self.fail_control_read_at == Some(self.control_reads) {
                return None;
            }
            Some(self.controls_down.contains(&control))
        }

        fn disable_control_action(&mut self, group: i32, control: u32) -> bool {
            self.disabled_controls.push((group, control));
            if self.fail_disable_at == Some(self.disabled_controls.len()) {
                return false;
            }
            true
        }

        fn key_down(&mut self, vk: i32) -> bool {
            self.keys.contains(&vk)
        }

        fn ability_state(&mut self, ped: u64, slot: i32) -> Option<(bool, bool)> {
            assert_eq!(ped, ME);
            self.abilities[slot as usize]
        }

        fn disable_special_ability(&mut self, ped: u64, slot: i32) -> bool {
            assert_eq!(ped, ME);
            self.disabled_abilities.push(slot);
            !self.fail_disable_ability
        }

        fn set_time_scale(&mut self, value: f32) -> bool {
            self.set_time_scale_calls.push(value);
            self.set_time_scale_ok
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    #[test]
    fn other_build_handles_buttons_abilities_and_caps_log() {
        let mut host = Mock::new();
        let mut st = State::new();
        let ability_btn = crate::natives::joaat_str("INPUT_SPECIAL_ABILITY");
        let second_btn = crate::natives::joaat_str("INPUT_SPECIAL_ABILITY_SECONDARY");
        host.controls_down = vec![ability_btn, second_btn];
        host.keys = vec![0x14, 0x51];
        host.abilities = [Some((true, true)), Some((false, false))];

        st.step(&mut host, ME, 1000);
        assert_eq!(st.mem, -1);
        assert_eq!(st.cin_mem, -1);
        assert_eq!(host.logs_with("block_slowmo on: special abilities disabled (another build: the time scales are not read)"), 1);
        assert_eq!(host.logs_with("cinematic contexts not patched (another build)"), 1);
        assert_eq!(host.logs_with("Caps Lock down: the game read INPUT_SPECIAL_ABILITY INPUT_SPECIAL_ABILITY_SECONDARY"), 1);
        assert_eq!(host.logs_with("(disabled)"), 1);
        assert_eq!(st.caps_said, 1);
        assert_eq!(host.disabled_controls.len(), 9);
        assert_eq!(host.disabled_controls[0], (0, ability_btn));
        assert_eq!(host.disabled_controls[8], (2, second_btn));
        assert_eq!(st.buttons, [ability_btn, crate::natives::joaat_str("INPUT_SPECIAL_ABILITY_PC"), second_btn]);
        assert_eq!(host.disabled_abilities, vec![0]);
        assert_eq!(host.logs_with("ability slots enabled before we disabled them: 1"), 1);
        assert_eq!(host.logs_with("ability active (slots 1): ended this frame; keys down: CapsLock+Q"), 1);
        assert_eq!(st.last_ability, 1000);
        assert_eq!(st.slots_said, 1);
        assert!(host.set_time_scale_calls.is_empty());
        assert!(!st.time_broken);

        st.step(&mut host, ME, 1100);
        assert_eq!(host.disabled_abilities, vec![0, 0]);
        assert_eq!(host.logs_with("ability active"), 2);
        assert_eq!(host.logs_with("Caps Lock down"), 1);
        assert_eq!(host.logs_with("ability slots enabled"), 1);

        host.abilities = [Some((false, false)), Some((true, false))];
        st.step(&mut host, ME, 1600);
        assert_eq!(st.last_ability, 1600);
        assert_eq!(st.slots_said, 2);
        assert_eq!(host.logs_with("ability slots enabled before we disabled them: 2"), 1);

        host.keys.clear();
        st.step(&mut host, ME, 1700);
        host.keys = vec![0x14];
        host.controls_down.clear();
        st.step(&mut host, ME, 1800);
        assert_eq!(st.caps_said, 2);
        assert_eq!(host.logs_with("Caps Lock down: the game read none of the ability's buttons (disabled)"), 1);
        for i in 0..10 {
            host.keys.clear();
            st.step(&mut host, ME, 1900 + i * 2);
            host.keys = vec![0x14];
            st.step(&mut host, ME, 1901 + i * 2);
        }
        assert_eq!(host.logs_with("Caps Lock down"), 10);
        assert_eq!(st.caps_said, 10);

        host.abilities = [Some((false, true)), Some((true, true))];
        st.step(&mut host, ME, 3000);
        assert_eq!(host.logs_with("ability active (slots 3): ended this frame; keys down: CapsLock"), 1);
        assert_eq!(host.disabled_abilities[host.disabled_abilities.len() - 2..], [0, 1]);

        let logs = host.logs.len();
        host.exists = false;
        st.step(&mut host, ME, 4000);
        assert_eq!(host.logs.len(), logs);
    }

    #[test]
    fn supported_build_resets_slow_time_scales() {
        let mut host = Mock::new();
        let mut st = State::new();
        host.install_supported();
        host.install_director(0);
        host.set_scales([0.5, 1.0, 1.0, 0.25, 1.0, 1.0, 1.0], 0.5);

        st.step(&mut host, ME, 1000);
        assert_eq!(st.mem, 1);
        assert_eq!(st.cin_mem, 1);
        assert_eq!(host.logs_with("block_slowmo on: special abilities disabled, the world's speed held at 1"), 1);
        assert_eq!(host.logs_with("the world slowed to 0.50 (scales 0.50 1.00 1.00 0.25 1.00 1.00 1.00): set back to 1 (1 so far); keys down: none"), 1);
        assert_eq!(st.blocked, 1);
        assert!(st.slow);
        assert_eq!(host.read_f32_direct(BASE + K_SCALES as u64), 1.0);
        assert_eq!(host.read_f32_direct(BASE + K_SCALES as u64 + 12), 1.0);
        assert_eq!(host.read_f32_direct(BASE + K_SCALES as u64 + 4), 1.0);
        assert_eq!(host.set_time_scale_calls, vec![1.0]);

        st.step(&mut host, ME, 2000);
        assert_eq!(st.blocked, 1);
        assert_eq!(host.logs_with("the world slowed"), 1);
        assert_eq!(host.set_time_scale_calls, vec![1.0, 1.0]);

        host.write_f32(BASE + K_FINAL as u64, 1.0);
        st.step(&mut host, ME, 3000);
        assert!(!st.slow);
        assert_eq!(host.logs_with("speed back to 1.00"), 1);

        host.set_scales([0.9, 0.9, 1.0, 1.0, 1.0, 1.0, 1.0], 0.5);
        host.keys = vec![0x14, 0x10];
        st.step(&mut host, ME, 4000);
        assert_eq!(host.logs_with("the world slowed to 0.50 (scales 0.90 0.90 1.00 1.00 1.00 1.00 1.00): set back to 1 (2 so far); keys down: CapsLock+Shift"), 1);
        assert_eq!(host.read_f32_direct(BASE + K_SCALES as u64), 1.0);
        assert_eq!(host.read_f32_direct(BASE + K_SCALES as u64 + 4), 1.0);
        assert_eq!(host.set_time_scale_calls.last(), Some(&1.0));

        host.read_fault = Some((BASE + K_FINAL as u64, BASE + K_FINAL as u64 + 4));
        st.step(&mut host, ME, 5000);
        assert!(st.time_broken);
        assert_eq!(host.logs_with("the time scales could not be read; left alone from now on"), 1);
        let calls = host.set_time_scale_calls.len();
        st.step(&mut host, ME, 6000);
        assert_eq!(host.set_time_scale_calls.len(), calls);

        let mut host2 = Mock::new();
        let mut st2 = State::new();
        host2.install_supported();
        host2.install_director(0);
        host2.set_scales([0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0], 0.5);
        host2.write_fault = Some((BASE + K_SCALES as u64, BASE + K_SCALES as u64 + 4));
        st2.step(&mut host2, ME, 1000);
        assert!(st2.time_broken);
        assert_eq!(host2.logs_with("setting the time scales back failed; left alone from now on"), 1);
        assert!(host2.set_time_scale_calls.is_empty());

        let mut host3 = Mock::new();
        let mut st3 = State::new();
        host3.install_supported();
        host3.install_director(0);
        host3.set_scales([0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0], 0.5);
        host3.set_time_scale_ok = false;
        st3.step(&mut host3, ME, 1000);
        assert!(st3.time_broken);
        assert_eq!(host3.read_f32_direct(BASE + K_SCALES as u64), 1.0);
        assert_eq!(host3.logs_with("setting the time scales back failed; left alone from now on"), 1);
    }

    #[test]
    fn cinematic_contexts_hold_idle_vehicle_and_restore() {
        let idle_ctx = 0x5000_0000u64;
        let other_ctx = 0x5000_1000u64;
        let vehicle_ctx = 0x5000_2000u64;
        let idle_orig = 0x7000_0000u64;
        let other_orig = 0x7000_1000u64;
        let vehicle_orig = 0x7000_2000u64;

        let mut host = Mock::new();
        let mut st = State::new();
        host.install_supported();
        host.install_director(3);
        host.install_context(0, idle_ctx, K_IDLE_CTX_HASH, idle_orig);
        host.install_context(1, other_ctx, 0x12345678, other_orig);
        host.install_context(2, vehicle_ctx, K_VEHICLE_CTX_HASH, vehicle_orig);

        st.step(&mut host, ME, 1000);
        assert_eq!(st.cin_mem, 1);
        assert_eq!(st.cond_count, 3);
        assert_eq!(st.cond_held, 2);
        assert!(st.cin_logged);
        assert_eq!(host.logs_with("cinematic cameras: 2 held off (idle camera off)"), 1);
        assert_eq!(host.read_u64_direct(idle_ctx + 0x28), K_CIN_NEVER_ACTIVE);
        assert_eq!(host.read_u64_direct(other_ctx + 0x28), K_CIN_NEVER_ACTIVE);
        assert_eq!(host.read_u64_direct(vehicle_ctx + 0x28), vehicle_orig);

        st.step(&mut host, ME, 2000);
        assert_eq!(st.cond_held, 2);
        assert_eq!(host.logs_with("cinematic cameras:"), 1);
        assert_eq!(host.read_u64_direct(idle_ctx + 0x28), K_CIN_NEVER_ACTIVE);

        st.set_idle_cam_enabled("res", true);
        assert!(st.is_idle_cam_enabled());
        assert_eq!(st.idle_cam_owner, "res");
        st.step(&mut host, ME, 3000);
        assert_eq!(st.cond_held, 1);
        assert_eq!(host.read_u64_direct(idle_ctx + 0x28), idle_orig);
        assert_eq!(host.read_u64_direct(other_ctx + 0x28), K_CIN_NEVER_ACTIVE);
        assert_eq!(host.read_u64_direct(vehicle_ctx + 0x28), vehicle_orig);

        st.resource_stopped("someone-else");
        assert!(st.is_idle_cam_enabled());
        assert_eq!(st.idle_cam_owner, "res");
        st.resource_stopped("res");
        assert!(!st.is_idle_cam_enabled());
        assert!(st.idle_cam_owner.is_empty());
        st.step(&mut host, ME, 4000);
        assert_eq!(st.cond_held, 2);
        assert_eq!(host.read_u64_direct(idle_ctx + 0x28), K_CIN_NEVER_ACTIVE);

        st.restore_cinematics(&mut host);
        assert_eq!(st.cond_held, 0);
        assert_eq!(st.cond_count, 3);
        assert_eq!(host.read_u64_direct(idle_ctx + 0x28), idle_orig);
        assert_eq!(host.read_u64_direct(other_ctx + 0x28), other_orig);
        assert_eq!(host.read_u64_direct(vehicle_ctx + 0x28), vehicle_orig);

        st.set_idle_cam_enabled("res2", true);
        st.step(&mut host, ME, 5000);
        assert_eq!(st.cond_held, 1);
        assert_eq!(host.read_u64_direct(idle_ctx + 0x28), idle_orig);
        assert_eq!(host.read_u64_direct(other_ctx + 0x28), K_CIN_NEVER_ACTIVE);

        host.write_u32(DIR + 0x27C, K_MAX_CIN_CTX + 1);
        st.step(&mut host, ME, 6000);
        assert_eq!(st.cond_count, 0);
        assert_eq!(st.cond_held, 0);
    }

    #[test]
    fn cinematic_fault_breaks_and_restore_still_attempts() {
        let ctx = 0x5000_0000u64;
        let orig = 0x7000_0000u64;
        let mut host = Mock::new();
        let mut st = State::new();
        host.install_supported();
        host.install_director(1);
        host.install_context(0, ctx, 0xABCDEF01, orig);
        host.read_fault = Some((ARR, ARR + 8));

        st.step(&mut host, ME, 1000);
        assert_eq!(st.cin_mem, 1);
        assert!(st.cin_broken);
        assert_eq!(host.logs_with("cinematic contexts could not be updated; left alone from now on"), 1);
        assert_eq!(host.read_u64_direct(ctx + 0x28), orig);
        let conds_before = st.cond_count;

        host.read_fault = None;
        st.step(&mut host, ME, 2000);
        assert_eq!(st.cond_count, conds_before);
        assert_eq!(host.read_u64_direct(ctx + 0x28), orig);

        st.restore_cinematics(&mut host);
        assert_eq!(st.cond_count, 1);
        assert_eq!(st.cond_held, 0);
        assert_eq!(host.read_u64_direct(ctx + 0x28), orig);
    }

    #[test]
    fn buttons_ability_failures_and_line_budget() {
        let btn = crate::natives::joaat_str("INPUT_SPECIAL_ABILITY");
        let mut host = Mock::new();
        let mut st = State::new();
        host.controls_down = vec![btn];
        host.keys = vec![0x14];
        host.fail_control_read_at = Some(2);
        st.step(&mut host, ME, 1000);
        assert!(st.buttons_broken);
        assert_eq!(host.logs_with("IS_CONTROL_PRESSED / DISABLE_CONTROL_ACTION failed (guarded): the ability's buttons are left alone"), 1);
        assert_eq!(host.logs_with("Caps Lock down: the game read INPUT_SPECIAL_ABILITY"), 1);
        assert_eq!(host.control_reads, 2);
        let disabled = host.disabled_controls.len();
        host.keys.clear();
        st.step(&mut host, ME, 2000);
        assert_eq!(host.disabled_controls.len(), disabled);
        assert!(st.caps_was);

        let mut host2 = Mock::new();
        let mut st2 = State::new();
        host2.fail_disable_at = Some(2);
        host2.abilities = [Some((false, false)), Some((true, false))];
        st2.step(&mut host2, ME, 1000);
        assert!(st2.buttons_broken);
        assert_eq!(host2.disabled_controls.len(), 2);
        assert!(!st2.ability_broken);

        let mut host3 = Mock::new();
        let mut st3 = State::new();
        host3.abilities = [Some((false, false)), None];
        st3.step(&mut host3, ME, 1000);
        assert!(st3.ability_broken);
        assert_eq!(host3.logs_with("the special ability natives failed (guarded), slot 1; left alone from now on"), 1);
        assert_eq!(host3.logs_with("ability slots enabled before we disabled them: 0 (none)"), 1);

        let mut host4 = Mock::new();
        let mut st4 = State::new();
        host4.abilities = [Some((true, true)), Some((false, false))];
        host4.fail_disable_ability = true;
        st4.step(&mut host4, ME, 1000);
        assert!(st4.ability_broken);
        assert_eq!(host4.logs_with("the special ability natives failed (guarded), slot 0; left alone from now on"), 1);
        assert_eq!(host4.logs_with("ability active"), 0);
        assert_eq!(st4.slots_said, 0);
        assert_eq!(host4.logs_with("ability slots enabled before we disabled them: 0 (none)"), 1);

        let mut host5 = Mock::new();
        let mut st5 = State::new();
        host5.install_supported();
        host5.install_director(0);
        st5.lines = 57;
        host5.abilities = [Some((true, true)), Some((false, false))];
        st5.step(&mut host5, ME, 1000);
        assert_eq!(st5.lines, 60);
        assert!(host5.logs.iter().any(|l| l == "slowmo: ability active (slots 1): ended this frame; keys down: none (last slowmo line)"));
        host5.abilities = [Some((true, true)), Some((true, true))];
        st5.step(&mut host5, ME, 2000);
        assert_eq!(st5.lines, 60);

        let mut host6 = Mock::new();
        let st6 = State::new();
        for vk in [0x14, 0x09, 0x10, 0x11, 0x12, 0x51, 0x45, 0x02, 0x01, 0x56] {
            host6.keys.push(vk);
        }
        assert_eq!(st6.keys_down(&mut host6), "CapsLock+Tab+Shift+Ctrl+Alt+Q+E+RightMouse+LeftMouse+V");
        host6.keys.clear();
        assert_eq!(st6.keys_down(&mut host6), "none");
    }
}
