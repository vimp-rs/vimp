use crate::boot;
use crate::settings::atof_prefix;
use crate::trace;
use crate::voice;

pub const K_DEFAULT_SERVER: &str = "127.0.0.1:7788";
pub const K_DEFAULT_MODEL: u64 = 0x32EDCFD0174003E8;
pub const K_VK_F11: i32 = 0x7A;
pub const K_VK_F4: i32 = 0x73;
pub const K_VK_DOWN: i32 = 0x28;
pub const K_DEFAULT_PHONE_ACTION: u32 = 0x4CF871D0;
pub const K_AUTOTEST_AT: [f32; 4] = [-2283.9, -5936.5, 2.9, 0.0];
pub const K_DEFAULT_DEV: &str = "0";
pub const K_DEFAULT_OBSERVE: &str = "0";
pub const K_DEFAULT_PHONE_KEYS: [i32; 1] = [b'T' as i32];

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub server: String,
    pub password: String,
    pub name: String,
    pub model: u64,
    pub tag_height: f32,
    pub delay_ms: i32,
    pub adaptive_delay: bool,
    pub delay_max_ms: i32,
    pub delay_stall_ms: i32,
    pub teleport_m: f32,
    pub ladder_sync: bool,
    pub error_blend_ms: i32,
    pub ped_run_on_ms: i32,
    pub send_real_model: bool,
    pub probe: bool,
    pub autotest_at: [f32; 4],
    pub autotest_teleport: bool,
    pub jump_place: i32,
    pub vista: bool,
    pub top_cam: f32,
    pub autotest_sweep: bool,
    pub sweep_node: bool,
    pub autotest_tp: bool,
    pub autotest_weapon: bool,
    pub car_ray_flags: i32,
    pub car_try: String,
    pub autotest_car: bool,
    pub autotest_bump: bool,
    pub clear_world_every: i32,
    pub car_clear: f32,
    pub car_snap: f32,
    pub car_pull: f32,
    pub car_predict_ms: i32,
    pub car_snap_lift: f32,
    pub car_snap_lift_moving: f32,
    pub car_lift: f32,
    pub autotest_enter: bool,
    pub players_only: bool,
    pub voice: bool,
    pub voice_key: i32,
    pub voice_mode: voice::Mode,
    pub voice_volume: f32,
    pub mic_gain: f32,
    pub vad_level: f32,
    pub voice_in: String,
    pub voice_out: String,
    pub voice_test_tone: bool,
    pub scripts: bool,
    pub js: bool,
    pub cs: String,
    pub server_keys: bool,
    pub observe: bool,
    pub observe_move: bool,
    pub motion_timeline: bool,
    pub sync_log: bool,
    pub mirror: bool,
    pub mirror_delay_ms: i32,
    pub mirror_offset: [f32; 2],
    pub mirror_veh_offset: [f32; 2],
    pub record: bool,
    pub jump_mode: i32,
    pub aim_face: bool,
    pub ahead_ms: i32,
    pub task_ms: i32,
    pub min_rate: f32,
    pub rate_cap: f32,
    pub blend_gain: f32,
    pub lead_goal_min_m: f32,
    pub ahead_cap: bool,
    pub walk_catchup: f32,
    pub stop_ahead: bool,
    pub stop_slide: f32,
    pub stand_turn: bool,
    pub stand_turn_dps: f32,
    pub stand_heading_deg: f32,
    pub jump_turn_pause_ms: i32,
    pub path_aim: bool,
    pub straight_turn_deg: f32,
    pub trim_max_m: f32,
    pub max_rate: f32,
    pub lead_ms: i32,
    pub autotest: bool,
    pub dev: bool,
    pub debug: bool,
    pub prompt_debug: bool,
    pub debug_key: i32,
    pub order_budget: i32,
    pub ped_guard: bool,
    pub enter_anim: bool,
    pub enter_no_jack: bool,
    pub enter_lock_door: bool,
    pub enter_keep: bool,
    pub leave_flags: i32,
    pub jump_vz_air: f32,
    pub jump_vz: f32,
    pub jump_hold_ms: i32,
    pub duck_sync: bool,
    pub climb_sync: bool,
    pub duck_drop_m: f32,
    pub body_points_all: bool,
    pub input_gait: bool,
    pub vault_detect: bool,
    pub run_horizon: bool,
    pub task_probe: bool,
    pub climb_follow: i32,
    pub crouch_probe: bool,
    pub copy_hit_guard: bool,
    pub melee_at_us: bool,
    pub melee_npc: bool,
    pub copy_health_floor: i32,
    pub respawn_ms: i32,
    pub shot_vehicle: bool,
    pub car_controls_send: bool,
    pub pad: String,
    pub jack_guard: bool,
    pub jack_sync: bool,
    pub jacked_leave: i32,
    pub pending_guard: i32,
    pub veh_state: bool,
    pub veh_look: bool,
    pub veh_parts: bool,
    pub veh_lights: bool,
    pub veh_burnout: bool,
    pub body_weapons: bool,
    pub look_sync: bool,
    pub point_key: i32,
    pub outfit_piece: bool,
    pub outfit_edit: bool,
    pub outfit_sync: bool,
    pub outfit_body: i32,
    pub outfit_allow: bool,
    pub outfit_mode: i32,
    pub outfit_ref: i32,
    pub copy_target: bool,
    pub damage_sync: bool,
    pub damage_by_me: i32,
    pub hurt_apply: i32,
    pub shot_sync: bool,
    pub death_sync: bool,
    pub aim_sync: bool,
    pub aim_extrap_ms: i32,
    pub empty_world: bool,
    pub conn_lost_after_ms: i32,
    pub conn_lost_seconds: i32,
    pub melee_blame: bool,
    pub melee_react: i32,
    pub log_upload: bool,
    pub crash_log: bool,
    pub hang_log_ms: i32,
    pub log_upload_previous: bool,
    pub log_previous_kb: i32,
    pub pause_keep_running: bool,
    pub pause_world_runs: bool,
    pub pause_block: bool,
    pub pause_hide_hud: bool,
    pub map_lift_car: i32,
    pub world_sweep: i32,
    pub world_sweep_radius: f32,
    pub npc_sync: bool,
    pub npc_damage: bool,
    pub npc_outfit: bool,
    pub npc_outfit_fallback: bool,
    pub npc_outfit_ref: i32,
    pub npc_react: bool,
    pub carry_sync: bool,
    pub npc_max: i32,
    pub npc_radius: f32,
    pub npc_rate: i32,
    pub npc_show_max: i32,
    pub npc_density: f32,
    pub weapon_drop_key: i32,
    pub weapon_pickup_key: i32,
    pub map_key: i32,
    pub map_show_ms: i32,
    pub map_lift: i32,
    pub map_lift_vehicle: bool,
    pub passenger_key: i32,
    pub car_copies_max: i32,
    pub car_park: bool,
    pub explosion_sync: bool,
    pub veh_wreck: bool,
    pub world_sync: bool,
    pub passenger_seats: i32,
    pub passenger_stay: bool,
    pub passenger_flag: i32,
    pub personal_dir: String,
    pub personal_pages: bool,
    pub theme: String,
    pub traffic_sync: bool,
    pub parked_sync: bool,
    pub traffic_max: i32,
    pub parked_max: i32,
    pub traffic_radius: f32,
    pub sync_scoreboard: bool,
    pub scoreboard_key: i32,
    pub net_batch: bool,
    pub net_quant: bool,
    pub net_session_token: bool,
    pub max_dgram_bytes: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phone {
    pub off: bool,
    pub put_away: bool,
    pub action: u32,
    pub action_on: bool,
    pub keys: Vec<i32>,
}

impl Default for Phone {
    fn default() -> Self {
        Phone {
            off: true,
            put_away: false,
            action: K_DEFAULT_PHONE_ACTION,
            action_on: true,
            keys: K_DEFAULT_PHONE_KEYS.to_vec(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    pub settings: Settings,
    pub phone: Phone,
    pub trace: trace::Options,
}

pub trait Host: boot::Host {
    fn module_dir(&mut self) -> String;
    fn computer_name(&mut self) -> String;
    fn commit(&mut self) -> String;
    fn build_date(&mut self) -> String;
    fn build_time(&mut self) -> String;
    fn trace_configure(&mut self, opts: &trace::Options, base: &str);
    fn trace_set_server_clock(&mut self);
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            server: K_DEFAULT_SERVER.to_string(),
            password: String::new(),
            name: String::new(),
            model: K_DEFAULT_MODEL,
            tag_height: 1.0,
            delay_ms: 70,
            adaptive_delay: true,
            delay_max_ms: 400,
            delay_stall_ms: 150,
            teleport_m: 8.0,
            ladder_sync: true,
            error_blend_ms: 200,
            ped_run_on_ms: 150,
            send_real_model: true,
            probe: false,
            autotest_at: K_AUTOTEST_AT,
            autotest_teleport: true,
            jump_place: 2,
            vista: false,
            top_cam: 0.0,
            autotest_sweep: false,
            sweep_node: true,
            autotest_tp: false,
            autotest_weapon: false,
            car_ray_flags: 2,
            car_try: "last".to_string(),
            autotest_car: false,
            autotest_bump: false,
            clear_world_every: 0,
            car_clear: 4.0,
            car_snap: 15.0,
            car_pull: 2.0,
            car_predict_ms: 300,
            car_snap_lift: 0.3,
            car_snap_lift_moving: 0.05,
            car_lift: 2.0,
            autotest_enter: false,
            players_only: true,
            voice: true,
            voice_key: b'N' as i32,
            voice_mode: voice::Mode::Ptt,
            voice_volume: 1.0,
            mic_gain: 1.0,
            vad_level: 0.02,
            voice_in: String::new(),
            voice_out: String::new(),
            voice_test_tone: false,
            scripts: true,
            js: false,
            cs: String::new(),
            server_keys: true,
            observe: false,
            observe_move: true,
            motion_timeline: true,
            sync_log: true,
            mirror: false,
            mirror_delay_ms: 1500,
            mirror_offset: [2.0, 0.0],
            mirror_veh_offset: [5.0, 0.0],
            record: false,
            jump_mode: 23,
            aim_face: true,
            ahead_ms: 500,
            task_ms: 0,
            min_rate: 0.8,
            rate_cap: 1.15,
            blend_gain: 2.0,
            lead_goal_min_m: 5.0,
            ahead_cap: true,
            walk_catchup: 1.25,
            stop_ahead: true,
            stop_slide: 0.0,
            stand_turn: true,
            stand_turn_dps: 540.0,
            stand_heading_deg: 6.0,
            jump_turn_pause_ms: 300,
            path_aim: true,
            straight_turn_deg: 8.0,
            trim_max_m: 0.0,
            max_rate: 1.4,
            lead_ms: 700,
            autotest: false,
            dev: false,
            debug: false,
            prompt_debug: false,
            debug_key: K_VK_F11,
            order_budget: 16,
            ped_guard: true,
            enter_anim: true,
            enter_no_jack: true,
            enter_lock_door: true,
            enter_keep: true,
            leave_flags: 1,
            jump_vz_air: 1.2,
            jump_vz: 2.5,
            jump_hold_ms: 800,
            duck_sync: false,
            climb_sync: false,
            duck_drop_m: 0.28,
            body_points_all: true,
            input_gait: true,
            vault_detect: true,
            run_horizon: true,
            task_probe: true,
            climb_follow: 2,
            crouch_probe: true,
            copy_hit_guard: true,
            melee_at_us: false,
            melee_npc: true,
            copy_health_floor: 100,
            respawn_ms: 400,
            shot_vehicle: true,
            car_controls_send: true,
            pad: String::new(),
            jack_guard: true,
            jack_sync: true,
            jacked_leave: 0,
            pending_guard: 1,
            veh_state: true,
            veh_look: true,
            veh_parts: true,
            veh_lights: true,
            veh_burnout: true,
            body_weapons: true,
            look_sync: true,
            point_key: b'B' as i32,
            outfit_piece: false,
            outfit_edit: false,
            outfit_sync: true,
            outfit_body: 1,
            outfit_allow: true,
            outfit_mode: 0,
            outfit_ref: 1,
            copy_target: true,
            damage_sync: true,
            damage_by_me: 1,
            hurt_apply: 1,
            shot_sync: true,
            death_sync: true,
            aim_sync: true,
            aim_extrap_ms: 80,
            empty_world: true,
            conn_lost_after_ms: 3000,
            conn_lost_seconds: 15,
            melee_blame: true,
            melee_react: 1,
            log_upload: true,
            crash_log: true,
            hang_log_ms: 5000,
            log_upload_previous: true,
            log_previous_kb: 256,
            pause_keep_running: true,
            pause_world_runs: true,
            pause_block: true,
            pause_hide_hud: true,
            map_lift_car: 250,
            world_sweep: 2,
            world_sweep_radius: 300.0,
            npc_sync: false,
            npc_damage: true,
            npc_outfit: true,
            npc_outfit_fallback: true,
            npc_outfit_ref: 0,
            npc_react: true,
            carry_sync: true,
            npc_max: 24,
            npc_radius: 120.0,
            npc_rate: 10,
            npc_show_max: 64,
            npc_density: 0.5,
            weapon_drop_key: 0,
            weapon_pickup_key: b'E' as i32,
            map_key: K_VK_DOWN,
            map_show_ms: 8000,
            map_lift: 200,
            map_lift_vehicle: true,
            passenger_key: b'G' as i32,
            car_copies_max: 96,
            car_park: true,
            explosion_sync: true,
            veh_wreck: true,
            world_sync: true,
            passenger_seats: 1,
            passenger_stay: true,
            passenger_flag: 184,
            personal_dir: String::new(),
            personal_pages: true,
            theme: String::new(),
            traffic_sync: false,
            parked_sync: false,
            traffic_max: 12,
            parked_max: 16,
            traffic_radius: 150.0,
            sync_scoreboard: false,
            scoreboard_key: K_VK_F4,
            net_batch: true,
            net_quant: true,
            net_session_token: true,
            max_dgram_bytes: 1200,
        }
    }
}

fn is_ws(b: u8) -> bool {
    b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' || b == 0x0b || b == 0x0c
}

pub fn atoi_c(text: &str) -> i32 {
    let b = text.as_bytes();
    let mut i = 0usize;
    while i < b.len() && is_ws(b[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        neg = b[i] == b'-';
        i += 1;
    }
    let mut v: i64 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        v = v.saturating_mul(10).saturating_add(i64::from(b[i] - b'0'));
        if v > i64::from(i32::MAX) + 1 {
            v = i64::from(i32::MAX) + 1;
        }
        i += 1;
    }
    let signed = if neg { -v } else { v };
    signed.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

pub fn atof_c(text: &str) -> f32 {
    atof_prefix(text) as f32
}

pub fn strtoul_c(text: &str, base: u32) -> u32 {
    let b = text.as_bytes();
    let mut i = 0usize;
    while i < b.len() && is_ws(b[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        neg = b[i] == b'-';
        i += 1;
    }
    if base == 16
        && i + 1 < b.len()
        && b[i] == b'0'
        && (b[i + 1] == b'x' || b[i + 1] == b'X')
    {
        i += 2;
    }
    let mut val: u64 = 0;
    let mut any = false;
    while i < b.len() {
        let d = match b[i] {
            b'0'..=b'9' => u32::from(b[i] - b'0'),
            b'a'..=b'f' => u32::from(b[i] - b'a') + 10,
            b'A'..=b'F' => u32::from(b[i] - b'A') + 10,
            _ => 100,
        };
        if d >= base {
            break;
        }
        any = true;
        val = val.saturating_mul(u64::from(base)).saturating_add(u64::from(d));
        if val > u64::from(u32::MAX) {
            val = u64::from(u32::MAX) + 1;
        }
        i += 1;
    }
    if !any {
        return 0;
    }
    if val > u64::from(u32::MAX) {
        return u32::MAX;
    }
    if neg {
        0u32.wrapping_sub(val as u32)
    } else {
        val as u32
    }
}

pub fn strtoull_hex(text: &str) -> u64 {
    let b = text.as_bytes();
    let mut i = 0usize;
    while i < b.len() && is_ws(b[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        neg = b[i] == b'-';
        i += 1;
    }
    if i + 1 < b.len() && b[i] == b'0' && (b[i + 1] == b'x' || b[i + 1] == b'X') {
        i += 2;
    }
    let mut val: u128 = 0;
    let mut any = false;
    while i < b.len() {
        let d = match b[i] {
            b'0'..=b'9' => u128::from(b[i] - b'0'),
            b'a'..=b'f' => u128::from(b[i] - b'a') + 10,
            b'A'..=b'F' => u128::from(b[i] - b'A') + 10,
            _ => break,
        };
        any = true;
        val = val.saturating_mul(16).saturating_add(d);
        if val > u128::from(u64::MAX) {
            val = u128::from(u64::MAX) + 1;
        }
        i += 1;
    }
    if !any {
        return 0;
    }
    if val > u128::from(u64::MAX) {
        return u64::MAX;
    }
    let v = val as u64;
    if neg {
        0u64.wrapping_sub(v)
    } else {
        v
    }
}

fn scan_float(bytes: &[u8], pos: &mut usize) -> Option<f32> {
    let mut i = *pos;
    while i < bytes.len() && is_ws(bytes[i]) {
        i += 1;
    }
    let start = i;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let mut digits = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        digits = true;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            digits = true;
            i += 1;
        }
    }
    if !digits {
        return None;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mark = i;
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let exp = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp {
            i = mark;
        }
    }
    let s = std::str::from_utf8(&bytes[start..i]).ok()?;
    let v = s.parse::<f32>().ok()?;
    *pos = i;
    Some(v)
}

fn parse_floats<const N: usize>(text: &str, out: &mut [f32; N]) -> usize {
    let b = text.as_bytes();
    let mut pos = 0usize;
    let mut n = 0usize;
    for idx in 0..N {
        if idx > 0 {
            if pos >= b.len() || b[pos] != b',' {
                break;
            }
            pos += 1;
        }
        match scan_float(b, &mut pos) {
            Some(v) => {
                out[idx] = v;
                n += 1;
            }
            None => break,
        }
    }
    n
}

pub fn parse_two_floats(text: &str, out: &mut [f32; 2]) -> usize {
    parse_floats(text, out)
}

pub fn parse_four_floats(text: &str, out: &mut [f32; 4]) -> usize {
    parse_floats(text, out)
}

fn or_default(boot: &mut boot::Boot, host: &mut impl boot::Host, key: &str, def: &str) -> String {
    let v = boot.ini_string(host, key, def);
    if v.is_empty() {
        def.to_string()
    } else {
        v
    }
}

fn ibool(v: bool) -> i32 {
    if v {
        1
    } else {
        0
    }
}

fn drop_flag(off: &mut String, flag: &mut bool, name: &str) {
    if *flag {
        off.push(' ');
        off.push_str(name);
        *flag = false;
    }
}

pub fn load_settings<H: Host>(b: &mut boot::Boot, host: &mut H) -> Loaded {
    let mut s = Settings::default();
    let mut phone = Phone::default();
    b.dir = host.module_dir();
    b.load_install_key(host);
    let pc = host.computer_name();
    let def_server = s.server.clone();
    s.server = b.ini_string(host, "server", &def_server);
    s.name = b.ini_text(host, "name", &pc);
    let mut who = String::new();
    for &c in s.name.as_bytes() {
        if c.is_ascii_alphanumeric() || c == b'-' || c == b'_' {
            who.push(c as char);
        }
    }
    let def_log = if who.is_empty() {
        "vimp.log".to_string()
    } else {
        format!("vimp-{}.log", who)
    };
    b.log_name = b.ini_string(host, "log", &def_log);
    let server_now = s.server.clone();
    b.keep_previous_log(host, &server_now);
    s.password = b.ini_text(host, "password", "");
    let model = b.ini_string(host, "model", "auto");
    s.send_real_model = model == "auto" || model.is_empty();
    if !s.send_real_model {
        s.model = strtoull_hex(&model);
    }
    let fallback = b.ini_string(host, "fallback_model", "");
    if !fallback.is_empty() {
        s.model = strtoull_hex(&fallback);
    }
    s.probe = b.ini_string(host, "probe", "0") == "1";
    s.mirror = b.ini_string(host, "mirror", "0") == "1";
    s.mirror_delay_ms = atoi_c(&b.ini_string(host, "mirror_delay_ms", "1500"));
    let mo = b.ini_string(host, "mirror_offset", "2,0");
    parse_two_floats(&mo, &mut s.mirror_offset);
    let mvo = b.ini_string(host, "mirror_vehicle_offset", "5,0");
    parse_two_floats(&mvo, &mut s.mirror_veh_offset);
    s.record = b.ini_string(host, "record", "0") == "1";
    let jm = b.ini_string(host, "jump_mode", "23");
    s.jump_mode = if jm == "test" {
        -1
    } else if jm == "off" {
        -2
    } else {
        atoi_c(&jm) % 26
    };
    s.debug = b.ini_string(host, "debug", "0") == "1";
    let dp = b.ini_string(host, "disable_phone", "1");
    phone.off = dp != "0";
    phone.put_away = dp == "2";
    let pa = b.ini_string(host, "phone_action", "INPUT_PHONE");
    phone.action_on = pa != "-1" && pa != "none" && !pa.is_empty();
    if pa.starts_with("0x") || pa.starts_with("0X") {
        phone.action = strtoul_c(&pa, 16);
    } else if !pa.is_empty() && pa.as_bytes()[0].is_ascii_digit() {
        phone.action = strtoul_c(&pa, 10);
    } else if phone.action_on {
        phone.action = crate::gamescripts::joaat(&pa);
    }
    phone.keys.clear();
    let keys = b.ini_string(host, "phone_key", "T");
    let mut at = 0usize;
    while at <= keys.len() {
        let comma = match keys[at..].find(',') {
            Some(p) => at + p,
            None => keys.len(),
        };
        let vk = vimp_ui::key_by_name(&keys[at..comma]);
        if vk != 0 {
            phone.keys.push(vk);
        }
        at = comma + 1;
    }
    s.prompt_debug = b.ini_string(host, "prompt_debug", "0") == "1";
    s.scripts = b.ini_string(host, "scripts", "1") != "0";
    s.js = b.ini_string(host, "js", "0") == "1";
    s.cs = b.ini_string(host, "cs", "0");
    s.server_keys = b.ini_string(host, "server_keys", "1") != "0";
    s.voice = b.ini_string(host, "voice", "1") != "0";
    let vk = vimp_ui::key_by_name(&b.ini_string(host, "voice_key", "N"));
    if vk != 0 {
        s.voice_key = vk;
    }
    s.voice_mode = voice::Mode::parse(&b.ini_string(host, "voice_mode", "ptt"));
    s.voice_volume = atof_c(&b.ini_string(host, "voice_volume", "1"));
    s.mic_gain = atof_c(&b.ini_string(host, "mic_gain", "1"));
    s.vad_level = atof_c(&b.ini_string(host, "voice_vad", "0.02"));
    s.voice_in = b.ini_string(host, "voice_input_device", "");
    s.voice_out = b.ini_string(host, "voice_output_device", "");
    s.voice_test_tone = b.ini_string(host, "voice_test_tone", "0") == "1";
    s.autotest = b.ini_string(host, "autotest", "0") == "1";
    s.observe = b.ini_string(host, "observe", K_DEFAULT_OBSERVE) == "1";
    s.car_clear = atof_c(&b.ini_string(host, "car_clear", "4"));
    s.clear_world_every = atoi_c(&b.ini_string(host, "clear_world_every", "0"));
    s.car_snap_lift = atof_c(&b.ini_string(host, "car_snap_lift", "0.3")).clamp(0.0, 1.0);
    s.car_snap_lift_moving =
        atof_c(&b.ini_string(host, "car_snap_lift_moving", "0.05")).clamp(0.0, 1.0);
    s.players_only = b.ini_string(host, "players_only", "1") != "0";
    s.autotest_bump = b.ini_string(host, "autotest_bump", "0") == "1";
    s.car_lift = atof_c(&b.ini_string(host, "car_lift", "2")).clamp(0.0, 10.0);
    s.autotest_car = b.ini_string(host, "autotest_car", "0") == "1";
    s.autotest_enter = b.ini_string(host, "autotest_enter", "0") == "1";
    s.car_try = b.ini_string(host, "car_try", "last");
    s.car_ray_flags = atoi_c(&b.ini_string(host, "car_ray_flags", "2"));
    s.autotest_weapon = b.ini_string(host, "autotest_weapon", "0") == "1";
    s.autotest_tp = b.ini_string(host, "autotest_tp", "0") == "1";
    s.autotest_sweep = b.ini_string(host, "autotest_sweep", "0") == "1";
    s.top_cam = atof_c(&b.ini_string(host, "top_cam", "0"));
    s.vista = b.ini_string(host, "vista", "0") == "1";
    if s.vista && s.top_cam <= 0.0 {
        s.top_cam = 28.0;
    }
    s.sweep_node = b.ini_string(host, "sweep_node", "1") != "0";
    let jp = b.ini_string(host, "jump_place", "clear");
    s.jump_place = if jp == "coords" {
        0
    } else if jp == "clear" {
        2
    } else {
        1
    };
    let a = b.ini_string(host, "autotest_at", "-2283.9,-5936.5,2.9,0");
    if a == "here" {
        s.autotest_teleport = false;
    } else {
        let mut ats = s.autotest_at;
        let n = parse_four_floats(&a, &mut ats);
        s.autotest_at = ats;
        s.autotest_teleport = n >= 3;
    }
    s.lead_ms = atoi_c(&b.ini_string(host, "lead_ms", "700"));
    s.min_rate = atof_c(&b.ini_string(host, "min_rate", "0.8"));
    s.task_ms = atoi_c(&b.ini_string(host, "task_ms", "0"));
    s.ahead_ms = atoi_c(&b.ini_string(host, "ahead_ms", "500"));
    s.aim_face = b.ini_string(host, "aim_face", "1") != "0";
    s.max_rate = atof_c(&b.ini_string(host, "max_rate", "1.4"));
    s.rate_cap = atof_c(&b.ini_string(host, "rate_cap", "1.15")).max(0.0);
    s.blend_gain = atof_c(&b.ini_string(host, "blend_gain", "2")).clamp(0.0, 20.0);
    s.lead_goal_min_m = atof_c(&b.ini_string(host, "lead_goal_min_m", "5")).clamp(0.0, 30.0);
    s.ahead_cap = b.ini_string(host, "ahead_cap", "1") != "0";
    s.walk_catchup = atof_c(&b.ini_string(host, "walk_catchup", "1.25")).clamp(1.0, 3.0);
    s.stop_ahead = b.ini_string(host, "stop_ahead", "1") != "0";
    s.stop_slide = atof_c(&b.ini_string(host, "stop_slide", "0")).clamp(0.0, 2.0);
    s.stand_turn = b.ini_string(host, "stand_turn", "1") != "0";
    s.stand_heading_deg = atof_c(&b.ini_string(host, "stand_heading_deg", "6")).clamp(0.0, 45.0);
    s.jump_turn_pause_ms =
        atoi_c(&b.ini_string(host, "jump_turn_pause_ms", "300")).clamp(0, 2000);
    s.stand_turn_dps =
        atof_c(&b.ini_string(host, "stand_turn_dps", "540")).clamp(30.0, 3600.0);
    s.path_aim = b.ini_string(host, "path_aim", "1") != "0";
    s.straight_turn_deg =
        atof_c(&b.ini_string(host, "straight_turn_deg", "8")).clamp(2.0, 45.0);
    s.trim_max_m = atof_c(&b.ini_string(host, "trim_max_m", "0")).clamp(0.0, 0.05);
    let dk = vimp_ui::key_by_name(&b.ini_string(host, "debug_key", "F11"));
    if dk != 0 {
        s.debug_key = dk;
    }
    s.ped_guard = b.ini_string(host, "ped_guard", "1") != "0";
    s.order_budget = atoi_c(&b.ini_string(host, "order_budget", "16")).clamp(0, 256);
    s.enter_anim = b.ini_string(host, "enter_anim", "1") != "0";
    s.enter_no_jack = b.ini_string(host, "enter_no_jack", "1") != "0";
    s.enter_lock_door = b.ini_string(host, "enter_lock_door", "1") != "0";
    s.enter_keep = b.ini_string(host, "enter_keep", "1") != "0";
    s.leave_flags = atoi_c(&b.ini_string(host, "leave_flags", "1"));
    s.jump_vz = atof_c(&b.ini_string(host, "jump_vz", "2.5"));
    s.jump_vz_air = atof_c(&b.ini_string(host, "jump_vz_air", "1.2")).clamp(0.0, 10.0);
    s.jump_hold_ms = atoi_c(&b.ini_string(host, "jump_hold_ms", "800")).max(100);
    let _stance_all = b.ini_string(host, "stance_sync", "0") == "1";
    s.duck_sync = b.ini_string(host, "duck_sync", "1") == "1";
    s.climb_sync = b.ini_string(host, "climb_sync", "1") == "1";
    s.copy_hit_guard = b.ini_string(host, "copy_hit_guard", "1") != "0";
    s.melee_at_us = b.ini_string(host, "melee_at_us", "0") == "1";
    s.melee_npc = b.ini_string(host, "melee_npc", "1") != "0";
    s.respawn_ms = atoi_c(&b.ini_string(host, "respawn_ms", "400")).clamp(0, 1500);
    s.copy_health_floor =
        atoi_c(&b.ini_string(host, "copy_health_floor", "100")).clamp(0, 200);
    s.personal_dir = b.ini_text(host, "personal_dir", "");
    s.personal_pages = b.ini_string(host, "personal_pages", "1") != "0";
    s.theme = b.ini_string(host, "theme", "");
    s.empty_world = b.ini_string(host, "empty_world", "1") != "0";
    s.conn_lost_after_ms = atoi_c(&b.ini_string(host, "conn_lost_after", "3")).clamp(0, 60) * 1000;
    s.conn_lost_seconds =
        atoi_c(&b.ini_string(host, "conn_lost_countdown", "15")).clamp(1, 300);
    s.melee_blame = b.ini_string(host, "melee_blame", "1") != "0";
    s.melee_react = if b.ini_string(host, "melee_react", "1") == "0" { 0 } else { 1 };
    s.car_park = b.ini_string(host, "car_park", "1") != "0";
    s.car_copies_max = atoi_c(&b.ini_string(host, "car_copies_max", "96")).clamp(1, 500);
    s.explosion_sync = b.ini_string(host, "explosion_sync", "1") != "0";
    s.veh_wreck = b.ini_string(host, "veh_wreck", "1") != "0";
    s.world_sync = b.ini_string(host, "world_sync", "1") != "0";
    s.traffic_max = atoi_c(&b.ini_string(host, "traffic_max", "12")).clamp(1, 48);
    s.parked_max = atoi_c(&b.ini_string(host, "parked_max", "16")).clamp(1, 48);
    s.traffic_radius = atof_c(&b.ini_string(host, "traffic_radius", "150")).clamp(40.0, 300.0);
    s.sync_scoreboard = b.ini_string(host, "sync_scoreboard", "0") == "1";
    s.scoreboard_key = vimp_ui::key_by_name(&b.ini_string(host, "scoreboard_key", "F4"));
    s.net_batch = b.ini_string(host, "net_batch", "1") != "0";
    s.net_quant = b.ini_string(host, "net_quant", "1") != "0";
    s.net_session_token = b.ini_string(host, "net_session_token", "1") != "0";
    s.max_dgram_bytes = atoi_c(&b.ini_string(host, "max_dgram_bytes", "1200")).clamp(512, 1200);
    s.log_upload = b.ini_string(host, "log_upload", "1") != "0";
    s.crash_log = b.ini_string(host, "crash_log", "1") != "0";
    s.hang_log_ms = atoi_c(&b.ini_string(host, "hang_log_ms", "5000")).clamp(0, 600000);
    if s.hang_log_ms > 0 && s.hang_log_ms < 1000 {
        s.hang_log_ms = 1000;
    }
    s.log_upload_previous = b.ini_string(host, "log_upload_previous", "1") != "0";
    s.log_previous_kb = atoi_c(&b.ini_string(host, "log_previous_kb", "256")).clamp(16, 4096);
    s.pause_keep_running = b.ini_string(host, "pause_keep_running", "1") != "0";
    s.npc_damage = b.ini_string(host, "npc_damage", "1") != "0";
    s.npc_outfit = b.ini_string(host, "npc_outfit", "1") != "0";
    s.carry_sync = b.ini_string(host, "carry_sync", "1") != "0";
    s.npc_react = b.ini_string(host, "npc_react", "1") != "0";
    s.npc_outfit_fallback = b.ini_string(host, "npc_outfit_fallback", "1") != "0";
    s.npc_outfit_ref = atoi_c(&b.ini_string(host, "npc_outfit_ref", "0")).clamp(0, 2);
    s.npc_max = atoi_c(&b.ini_string(host, "npc_max", "24")).clamp(1, 64);
    s.npc_radius = atof_c(&b.ini_string(host, "npc_radius", "120")).clamp(20.0, 300.0);
    s.npc_rate = atoi_c(&b.ini_string(host, "npc_rate", "10")).clamp(1, 20);
    s.npc_show_max = atoi_c(&b.ini_string(host, "npc_show_max", "64")).clamp(0, 256);
    s.npc_density = atof_c(&b.ini_string(host, "npc_density", "0.5")).clamp(0.0, 1.0);
    s.pause_world_runs = b.ini_string(host, "pause_world_runs", "1") != "0";
    s.pause_block = b.ini_string(host, "pause_block", "1") != "0";
    s.pause_hide_hud = b.ini_string(host, "pause_hide_hud", "1") != "0";
    s.world_sweep = atoi_c(&b.ini_string(host, "world_sweep", "2")).max(0);
    s.world_sweep_radius =
        atof_c(&b.ini_string(host, "world_sweep_radius", "300")).clamp(50.0, 1000.0);
    s.weapon_drop_key = vimp_ui::key_by_name(&b.ini_string(host, "weapon_drop_key", "none"));
    s.weapon_pickup_key = vimp_ui::key_by_name(&b.ini_string(host, "weapon_pickup_key", "E"));
    s.passenger_key = vimp_ui::key_by_name(&b.ini_string(host, "passenger_key", "G"));
    s.map_key = vimp_ui::key_by_name(&b.ini_string(host, "map_key", "DOWN"));
    s.map_show_ms =
        (atof_prefix(&b.ini_string(host, "map_show_s", "8")).clamp(0.0, 60.0) * 1000.0) as i32;
    s.map_lift = atoi_c(&b.ini_string(host, "map_lift", "200")).clamp(0, 600);
    let mlv = b.ini_string(host, "map_lift_vehicle", "1");
    let px = atoi_c(&mlv);
    s.map_lift_vehicle = mlv != "0";
    s.map_lift_car = if px > 1 { px.clamp(0, 700) } else { 250 };
    s.passenger_seats = if b.ini_string(host, "passenger_seats", "model") == "max" {
        0
    } else {
        1
    };
    s.passenger_stay = b.ini_string(host, "passenger_stay", "1") != "0";
    s.passenger_flag = atoi_c(&b.ini_string(host, "passenger_flag", "184")).clamp(0, 1000);
    s.crouch_probe = b.ini_string(host, "crouch_probe", "1") != "0";
    s.input_gait = b.ini_string(host, "input_gait", "1") != "0";
    s.vault_detect = b.ini_string(host, "vault_detect", "1") != "0";
    s.run_horizon = b.ini_string(host, "run_horizon", "1") != "0";
    let cf = b.ini_string(host, "climb_follow", "anim");
    s.climb_follow = if cf == "0" {
        0
    } else {
        if cf == "pose" || cf == "1" {
            1
        } else {
            2
        }
    };
    s.task_probe = b.ini_string(host, "task_probe", "1") != "0";
    s.body_points_all = b.ini_string(host, "body_points_all", "1") != "0";
    s.duck_drop_m = atof_c(&b.ini_string(host, "duck_drop_m", "0.28")).clamp(0.10, 0.80);
    s.pad = b.ini_string(host, "pad", "");
    s.jack_guard = b.ini_string(host, "jack_guard", "1") != "0";
    s.jack_sync = b.ini_string(host, "jack_sync", "1") != "0";
    s.jacked_leave = atoi_c(&b.ini_string(host, "jacked_leave", "0"));
    let pg = b.ini_string(host, "pending_guard", "1");
    s.pending_guard = if pg == "0" {
        0
    } else if pg == "watch" {
        2
    } else {
        1
    };
    s.veh_state = b.ini_string(host, "veh_state", "1") != "0";
    s.veh_look = b.ini_string(host, "veh_look", "1") != "0";
    s.veh_parts = b.ini_string(host, "veh_parts", "1") != "0";
    s.veh_burnout = b.ini_string(host, "veh_burnout", "1") != "0";
    s.veh_lights = b.ini_string(host, "veh_lights", "1") != "0";
    s.body_weapons = b.ini_string(host, "body_weapons", "1") != "0";
    s.look_sync = b.ini_string(host, "look_sync", "1") != "0";
    s.point_key = vimp_ui::key_by_name(&b.ini_string(host, "point_key", "B"));
    s.outfit_piece = b.ini_string(host, "outfit_piece", "1") != "0";
    s.outfit_edit = b.ini_string(host, "outfit_edit", "1") != "0";
    s.outfit_sync = b.ini_string(host, "outfit_sync", "1") != "0";
    s.outfit_body = atoi_c(&b.ini_string(host, "outfit_body", "1")).clamp(0, 2);
    s.outfit_allow = b.ini_string(host, "outfit_allow", "1") != "0";
    s.outfit_mode = atoi_c(&b.ini_string(host, "outfit_mode", "0")).clamp(0, 2);
    s.outfit_ref = atoi_c(&b.ini_string(host, "outfit_ref", "0")).clamp(0, 2);
    s.copy_target = b.ini_string(host, "copy_target", "1") != "0";
    s.damage_sync = b.ini_string(host, "damage_sync", "1") != "0";
    s.damage_by_me = atoi_c(&b.ini_string(host, "damage_by_me", "1")).clamp(0, 2);
    s.hurt_apply = if b.ini_string(host, "hurt_apply", "1") == "0" { 0 } else { 1 };
    s.shot_sync = b.ini_string(host, "shot_sync", "1") != "0";
    s.shot_vehicle = b.ini_string(host, "shot_vehicle", "1") != "0";
    s.death_sync = b.ini_string(host, "death_sync", "1") != "0";
    s.aim_sync = b.ini_string(host, "aim_sync", "1") != "0";
    s.aim_extrap_ms = atoi_c(&b.ini_string(host, "aim_extrap_ms", "80")).clamp(0, 250);
    s.tag_height = atof_c(&b.ini_string(host, "tag_height", "1.0"));
    s.delay_ms = atoi_c(&b.ini_string(host, "delay_ms", "70"));
    s.adaptive_delay = b.ini_string(host, "adaptive_delay", "1") != "0";
    s.delay_max_ms = s.delay_ms.max(atoi_c(&b.ini_string(host, "delay_max_ms", "400")));
    s.delay_stall_ms = atoi_c(&b.ini_string(host, "delay_stall_ms", "150")).max(0);
    s.teleport_m = atof_c(&b.ini_string(host, "teleport_m", "8"));
    s.ladder_sync = b.ini_string(host, "ladder_sync", "1") != "0";
    s.error_blend_ms = atoi_c(&b.ini_string(host, "error_blend_ms", "200")).clamp(0, 1000);
    s.ped_run_on_ms = atoi_c(&b.ini_string(host, "ped_run_on_ms", "150")).clamp(0, 250);
    s.dev = b.ini_string(host, "dev", K_DEFAULT_DEV) == "1";
    let trace_def = if s.dev { "1" } else { "0" };
    let trace_on = or_default(b, host, "trace", trace_def) == "1";
    let trace_base = boot::log_base(&b.log_name);
    let mut to = trace::Options::default();
    to.enabled = trace_on;
    let tf = b.ini_string(host, "trace_file", "");
    to.file = if tf.is_empty() {
        format!("{}{}.trace.jsonl", b.dir, trace_base)
    } else {
        format!("{}{}", b.dir, tf)
    };
    to.legacy_log = b.ini_string(host, "trace_legacy_log", "1") != "0";
    let lvl = b.ini_string(host, "trace_level", "info");
    to.min_level = if lvl == "error" {
        trace::Level::Error
    } else if lvl == "warn" {
        trace::Level::Warn
    } else if lvl == "debug" {
        trace::Level::Debug
    } else {
        trace::Level::Info
    };
    let snap_def = if s.debug { "2" } else { "0" };
    let snap_raw = or_default(b, host, "trace_snapshot_hz", snap_def);
    let mut snap_hz = atoi_c(&snap_raw);
    if snap_hz < 0 {
        snap_hz = if s.debug { 2 } else { 0 };
    }
    to.snapshot_hz = snap_hz;
    let csv_def = if s.vista { "1" } else { "0" };
    to.csv_compat = or_default(b, host, "trace_csv", csv_def) == "1";
    host.trace_configure(&to, &trace_base);
    host.trace_set_server_clock();
    if trace_on {
        let line = format!(
            "trace: {} (legacy_log {}, level {}, snapshot_hz {}, csv {})",
            to.file,
            ibool(to.legacy_log),
            lvl,
            snap_hz,
            ibool(to.csv_compat)
        );
        b.logf(host, &line);
    }
    if !s.dev {
        let mut off = String::new();
        drop_flag(&mut off, &mut s.mirror, "mirror=1");
        drop_flag(&mut off, &mut s.probe, "probe=1");
        drop_flag(&mut off, &mut s.record, "record=1");
        drop_flag(&mut off, &mut s.autotest, "autotest=1");
        drop_flag(&mut off, &mut s.observe, "observe=1");
        drop_flag(&mut off, &mut s.vista, "vista=1");
        drop_flag(&mut off, &mut s.voice_test_tone, "voice_test_tone=1");
        if s.top_cam > 0.0 {
            off.push_str(" top_cam");
            s.top_cam = 0.0;
        }
        if s.jump_mode == -1 {
            off.push_str(" jump_mode=test");
            s.jump_mode = 5;
        }
        if !off.is_empty() {
            let line = format!("dev tools off: ignoring{} (set dev=1 to use them)", off);
            b.logf(host, &line);
        }
    }
    if b.ini_string(host, "sync_stats", "0") == "1" && !s.observe {
        s.observe = true;
        s.observe_move = false;
    }
    s.motion_timeline = b.ini_string(host, "motion_timeline", "1") != "0";
    s.sync_log = b.ini_string(host, "sync_log", "1") != "0";
    let obs = if s.observe {
        if s.observe_move {
            " (moves us beside the remote player)"
        } else {
            " (sync_stats: measures only)"
        }
    } else {
        ""
    };
    let line = format!(
        "sync: motion_timeline {}, sync_log {}, observe {}{}",
        ibool(s.motion_timeline),
        ibool(s.sync_log),
        ibool(s.observe),
        obs
    );
    b.logf(host, &line);
    let adapt = if s.adaptive_delay {
        format!(" (adaptive, up to {} ms)", s.delay_max_ms)
    } else {
        String::new()
    };
    let line = format!(
        "settings: server {}, name '{}', model 0x{:016X}, move lead, delay {} ms{}",
        s.server, s.name, s.model, s.delay_ms, adapt
    );
    b.logf(host, &line);
    let line = format!(
        "build: vimp.asi commit {}, built {} {}; log {}",
        host.commit(),
        host.build_date(),
        host.build_time(),
        b.log_name
    );
    b.logf(host, &line);
    let line = format!(
        "options: players_only {}, car_clear {:.1}, car_snap {:.1}, car_pull {:.1}, ahead_ms {}, lead_ms {}, voice {}, debug {}, dev {}",
        ibool(s.players_only),
        s.car_clear,
        s.car_snap,
        s.car_pull,
        s.ahead_ms,
        s.lead_ms,
        ibool(s.voice),
        ibool(s.debug),
        ibool(s.dev)
    );
    b.logf(host, &line);
    let line = format!(
        "rp-sync-v2: ahead_cap {} (the server may change it: vimp_ahead_cap)",
        ibool(s.ahead_cap)
    );
    b.logf(host, &line);
    let line = format!(
        "pause: pause_keep_running {}, pause_world_runs {}, pause_block {}; world: world_sweep {} s within {:.0} m (players_only {}, empty_world {})",
        ibool(s.pause_keep_running),
        ibool(s.pause_world_runs),
        ibool(s.pause_block),
        s.world_sweep,
        s.world_sweep_radius,
        ibool(s.players_only),
        ibool(s.empty_world)
    );
    b.logf(host, &line);
    let line = format!(
        "npcs: npc_sync {}, npc_damage {}, npc_outfit {}, npc_react {}, npc_max {}, npc_radius {:.0} m, npc_rate {}, npc_show_max {}, npc_density {:.2}",
        ibool(s.npc_sync),
        ibool(s.npc_damage),
        ibool(s.npc_outfit),
        ibool(s.npc_react),
        s.npc_max,
        s.npc_radius,
        s.npc_rate,
        s.npc_show_max,
        s.npc_density
    );
    b.logf(host, &line);
    let line = format!(
        "lead: rate_cap {:.2}, lead_goal_min_m {:.1}, blend_gain {:.1}; a copy is never slid, only placed when a gap lasts",
        s.rate_cap, s.lead_goal_min_m, s.blend_gain
    );
    b.logf(host, &line);
    let line = format!(
        "placing: car_snap_lift {:.2}, car_snap_lift_moving {:.2}",
        s.car_snap_lift, s.car_snap_lift_moving
    );
    b.logf(host, &line);
    let line = format!(
        "anim options: ped_guard {}, enter_anim {}, enter_keep {}, leave_flags {}, jump_mode {}, jump_vz {:.1}, jump_hold_ms {}, duck_sync {}, climb_sync {}, jack_guard {}",
        ibool(s.ped_guard),
        ibool(s.enter_anim),
        ibool(s.enter_keep),
        s.leave_flags,
        s.jump_mode,
        s.jump_vz,
        s.jump_hold_ms,
        ibool(s.duck_sync),
        ibool(s.climb_sync),
        ibool(s.jack_guard)
    );
    b.logf(host, &line);
    let line = format!(
        "jack options: jack_sync {}, jacked_leave {}",
        ibool(s.jack_sync),
        s.jacked_leave
    );
    b.logf(host, &line);
    let line = format!(
        "duck options: the crouch button, checked by the head; duck_drop_m {:.2}",
        s.duck_drop_m
    );
    b.logf(host, &line);
    if !b.ini_string(host, "duck_detect", "").is_empty()
        || !b.ini_string(host, "duck_height", "").is_empty()
    {
        let line = "duck options: duck_detect and duck_height in vimp.ini are no longer read: the crouch button, checked by the head, always tells a crouch";
        b.logf(host, line);
    }
    let pg_name = if s.pending_guard == 2 {
        "watch"
    } else if s.pending_guard != 0 {
        "1"
    } else {
        "0"
    };
    let line = format!(
        "port options: pending_guard {}, veh_state {}, veh_look {}, veh_parts {}, veh_burnout {}, veh_lights {}, outfit_sync {}, outfit_body {}, outfit_allow {}, outfit_mode {}",
        pg_name,
        ibool(s.veh_state),
        ibool(s.veh_look),
        ibool(s.veh_parts),
        ibool(s.veh_burnout),
        ibool(s.veh_lights),
        ibool(s.outfit_sync),
        s.outfit_body,
        ibool(s.outfit_allow),
        s.outfit_mode
    );
    b.logf(host, &line);
    let line = format!(
        "pvp options: copy_target {}, damage_sync {}, damage_by_me {}, hurt_apply {}, shot_sync {}, death_sync {}, aim_sync {}",
        ibool(s.copy_target),
        ibool(s.damage_sync),
        s.damage_by_me,
        s.hurt_apply,
        ibool(s.shot_sync),
        ibool(s.death_sync),
        ibool(s.aim_sync)
    );
    b.logf(host, &line);
    let line = format!(
        "gear options: body_weapons {}, point_key 0x{:02X}",
        ibool(s.body_weapons),
        s.point_key
    );
    b.logf(host, &line);
    Loaded {
        settings: s,
        phone,
        trace: to,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crashlog::LogIdentity;
    use std::collections::BTreeMap;

    struct Mock {
        calls: Vec<String>,
        env: BTreeMap<String, String>,
        ini: BTreeMap<String, String>,
        dir: String,
        pc: String,
        commit: String,
        date: String,
        time: String,
        trace_cfg: Vec<(trace::Options, String)>,
        clock_calls: usize,
        trace_lines: Vec<String>,
        console_lines: Vec<String>,
        log_open: bool,
        log_bytes: String,
        files: BTreeMap<String, Vec<u8>>,
        created: Vec<String>,
        local_time: (u32, u32, u32, u32),
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                calls: Vec::new(),
                env: BTreeMap::new(),
                ini: BTreeMap::new(),
                dir: "C:\\vimp\\".to_string(),
                pc: "DESKTOP-1".to_string(),
                commit: "abc123".to_string(),
                date: "Dec 25 2026".to_string(),
                time: "10:00:00".to_string(),
                trace_cfg: Vec::new(),
                clock_calls: 0,
                trace_lines: Vec::new(),
                console_lines: Vec::new(),
                log_open: false,
                log_bytes: String::new(),
                files: BTreeMap::new(),
                created: Vec::new(),
                local_time: (9, 5, 7, 42),
            }
        }

        fn ini(&mut self, key: &str, value: &str) {
            self.ini.insert(key.to_string(), value.to_string());
        }

        fn env(&mut self, key: &str, value: &str) {
            self.env.insert(key.to_string(), value.to_string());
        }

        fn load(&mut self) -> (boot::Boot, Loaded) {
            let mut b = boot::Boot::new();
            let loaded = load_settings(&mut b, self);
            (b, loaded)
        }
    }

    impl boot::Host for Mock {
        fn env(&mut self, name: &str) -> Option<String> {
            self.calls.push(format!("env:{}", name));
            self.env.get(name).cloned()
        }
        fn ini_get(&mut self, section: &str, key: &str, def: &str, path: &str) -> String {
            self.calls
                .push(format!("ini:{}:{}:{}:{}", section, key, def, path));
            self.ini.get(key).cloned().unwrap_or_else(|| def.to_string())
        }
        fn stream_state(&mut self) -> Option<i32> {
            None
        }
        fn random_bytes(&mut self, len: usize) -> Option<Vec<u8>> {
            self.calls.push(format!("random:{}", len));
            None
        }
        fn create_dir(&mut self, dir: &str) {
            self.created.push(dir.to_string());
        }
        fn read_file(&mut self, path: &str) -> Option<Vec<u8>> {
            self.calls.push(format!("read_file:{}", path));
            self.files.get(path).cloned()
        }
        fn write_file(&mut self, path: &str, data: &[u8]) -> bool {
            self.files.insert(path.to_string(), data.to_vec());
            true
        }
        fn append_file(&mut self, path: &str, data: &[u8]) -> bool {
            self.files
                .entry(path.to_string())
                .or_default()
                .extend_from_slice(data);
            true
        }
        fn move_replace(&mut self, from: &str, to: &str) -> bool {
            if let Some(data) = self.files.remove(from) {
                self.files.insert(to.to_string(), data);
                true
            } else {
                false
            }
        }
        fn file_exists(&mut self, path: &str) -> bool {
            self.files.contains_key(path)
        }
        fn local_time(&mut self) -> (u32, u32, u32, u32) {
            self.local_time
        }
        fn log_server_time(&mut self) -> Option<u32> {
            None
        }
        fn trace_log_line(&mut self, line: &str) {
            self.trace_lines.push(line.to_string());
        }
        fn trace_skips_legacy(&self) -> bool {
            false
        }
        fn console_push(&mut self, line: &str) {
            self.console_lines.push(line.to_string());
        }
        fn log_open(&mut self, path: &str) -> bool {
            self.calls.push(format!("log_open:{}", path));
            self.log_open = true;
            true
        }
        fn log_write(&mut self, text: &str) {
            self.log_bytes.push_str(text);
        }
        fn log_open_marker(&mut self, _path: &str) -> bool {
            false
        }
        fn log_marker_write(&mut self, _text: &str) {}
        fn log_identity(&mut self, _path: &str) -> Option<LogIdentity> {
            None
        }
        fn file_tail(&mut self, _path: &str, _limit: usize) -> Option<String> {
            None
        }
    }

    impl Host for Mock {
        fn module_dir(&mut self) -> String {
            self.dir.clone()
        }
        fn computer_name(&mut self) -> String {
            self.pc.clone()
        }
        fn commit(&mut self) -> String {
            self.commit.clone()
        }
        fn build_date(&mut self) -> String {
            self.date.clone()
        }
        fn build_time(&mut self) -> String {
            self.time.clone()
        }
        fn trace_configure(&mut self, opts: &trace::Options, base: &str) {
            self.trace_cfg.push((opts.clone(), base.to_string()));
        }
        fn trace_set_server_clock(&mut self) {
            self.clock_calls += 1;
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn defaults_after_load_and_log_lines() {
        let mut m = Mock::new();
        let (b, l) = m.load();
        let s = &l.settings;
        assert_eq!(b.dir, "C:\\vimp\\");
        assert_eq!(b.log_name, "vimp-DESKTOP-1.log");
        assert_eq!(b.session_mark, "C:\\vimp\\vimp-DESKTOP-1-sesion.txt");
        assert_eq!(b.log_path, "C:\\vimp\\vimp-DESKTOP-1.log");
        assert_eq!(s.server, "127.0.0.1:7788");
        assert_eq!(s.password, "");
        assert_eq!(s.name, "DESKTOP-1");
        assert_eq!(s.model, K_DEFAULT_MODEL);
        assert!(s.send_real_model);
        assert_eq!(s.tag_height, 1.0);
        assert_eq!(s.delay_ms, 70);
        assert!(s.adaptive_delay);
        assert_eq!(s.delay_max_ms, 400);
        assert_eq!(s.delay_stall_ms, 150);
        assert_eq!(s.teleport_m, 8.0);
        assert!(s.ladder_sync);
        assert_eq!(s.error_blend_ms, 200);
        assert_eq!(s.ped_run_on_ms, 150);
        assert!(!s.probe && !s.mirror && !s.record && !s.autotest && !s.observe);
        assert!(s.autotest_teleport);
        assert_eq!(s.autotest_at, K_AUTOTEST_AT);
        assert_eq!(s.jump_place, 2);
        assert!(!s.vista);
        assert_eq!(s.top_cam, 0.0);
        assert!(s.sweep_node);
        assert_eq!(s.car_ray_flags, 2);
        assert_eq!(s.car_try, "last");
        assert!(close(s.car_clear, 4.0));
        assert!(close(s.car_snap, 15.0));
        assert!(close(s.car_pull, 2.0));
        assert_eq!(s.car_predict_ms, 300);
        assert!(close(s.car_snap_lift, 0.3));
        assert!(close(s.car_snap_lift_moving, 0.05));
        assert!(close(s.car_lift, 2.0));
        assert!(s.players_only && s.voice && s.scripts && s.server_keys);
        assert!(!s.js);
        assert_eq!(s.cs, "0");
        assert_eq!(s.voice_key, b'N' as i32);
        assert_eq!(s.voice_mode, voice::Mode::Ptt);
        assert_eq!(s.voice_volume, 1.0);
        assert_eq!(s.mic_gain, 1.0);
        assert!(close(s.vad_level, 0.02));
        assert_eq!(s.mirror_delay_ms, 1500);
        assert_eq!(s.mirror_offset, [2.0, 0.0]);
        assert_eq!(s.mirror_veh_offset, [5.0, 0.0]);
        assert_eq!(s.jump_mode, 23);
        assert_eq!(s.ahead_ms, 500);
        assert_eq!(s.task_ms, 0);
        assert!(close(s.min_rate, 0.8));
        assert!(close(s.rate_cap, 1.15));
        assert!(close(s.blend_gain, 2.0));
        assert!(close(s.lead_goal_min_m, 5.0));
        assert!(s.ahead_cap && s.stop_ahead && s.stand_turn && s.path_aim);
        assert!(close(s.walk_catchup, 1.25));
        assert_eq!(s.stop_slide, 0.0);
        assert!(close(s.stand_turn_dps, 540.0));
        assert!(close(s.stand_heading_deg, 6.0));
        assert_eq!(s.jump_turn_pause_ms, 300);
        assert!(close(s.straight_turn_deg, 8.0));
        assert_eq!(s.trim_max_m, 0.0);
        assert!(close(s.max_rate, 1.4));
        assert_eq!(s.lead_ms, 700);
        assert!(!s.dev && !s.debug && !s.prompt_debug);
        assert_eq!(s.debug_key, K_VK_F11);
        assert_eq!(s.order_budget, 16);
        assert!(s.ped_guard && s.enter_anim && s.enter_no_jack && s.enter_lock_door && s.enter_keep);
        assert_eq!(s.leave_flags, 1);
        assert!(close(s.jump_vz_air, 1.2));
        assert!(close(s.jump_vz, 2.5));
        assert_eq!(s.jump_hold_ms, 800);
        assert!(s.duck_sync && s.climb_sync);
        assert!(close(s.duck_drop_m, 0.28));
        assert!(s.body_points_all && s.input_gait && s.vault_detect && s.run_horizon && s.task_probe);
        assert_eq!(s.climb_follow, 2);
        assert!(s.crouch_probe && s.copy_hit_guard && s.melee_npc);
        assert!(!s.melee_at_us);
        assert_eq!(s.copy_health_floor, 100);
        assert_eq!(s.respawn_ms, 400);
        assert!(s.shot_vehicle && s.car_controls_send);
        assert_eq!(s.pad, "");
        assert!(s.jack_guard && s.jack_sync);
        assert_eq!(s.jacked_leave, 0);
        assert_eq!(s.pending_guard, 1);
        assert!(s.veh_state && s.veh_look && s.veh_parts && s.veh_lights && s.veh_burnout);
        assert!(s.body_weapons && s.look_sync);
        assert_eq!(s.point_key, b'B' as i32);
        assert!(s.outfit_piece && s.outfit_edit && s.outfit_sync && s.outfit_allow);
        assert_eq!(s.outfit_body, 1);
        assert_eq!(s.outfit_mode, 0);
        assert_eq!(s.outfit_ref, 0);
        assert!(s.copy_target && s.damage_sync && s.shot_sync && s.death_sync && s.aim_sync);
        assert_eq!(s.damage_by_me, 1);
        assert_eq!(s.hurt_apply, 1);
        assert_eq!(s.aim_extrap_ms, 80);
        assert!(s.empty_world);
        assert_eq!(s.conn_lost_after_ms, 3000);
        assert_eq!(s.conn_lost_seconds, 15);
        assert!(s.melee_blame);
        assert_eq!(s.melee_react, 1);
        assert!(s.log_upload && s.crash_log && s.log_upload_previous);
        assert_eq!(s.hang_log_ms, 5000);
        assert_eq!(s.log_previous_kb, 256);
        assert!(s.pause_keep_running && s.pause_world_runs && s.pause_block && s.pause_hide_hud);
        assert_eq!(s.map_lift_car, 250);
        assert_eq!(s.world_sweep, 2);
        assert!(close(s.world_sweep_radius, 300.0));
        assert!(!s.npc_sync);
        assert!(s.npc_damage && s.npc_outfit && s.npc_outfit_fallback && s.npc_react && s.carry_sync);
        assert_eq!(s.npc_outfit_ref, 0);
        assert_eq!(s.npc_max, 24);
        assert!(close(s.npc_radius, 120.0));
        assert_eq!(s.npc_rate, 10);
        assert_eq!(s.npc_show_max, 64);
        assert!(close(s.npc_density, 0.5));
        assert_eq!(s.weapon_drop_key, 0);
        assert_eq!(s.weapon_pickup_key, b'E' as i32);
        assert_eq!(s.map_key, K_VK_DOWN);
        assert_eq!(s.map_show_ms, 8000);
        assert_eq!(s.map_lift, 200);
        assert!(s.map_lift_vehicle);
        assert_eq!(s.passenger_key, b'G' as i32);
        assert_eq!(s.car_copies_max, 96);
        assert!(s.car_park && s.explosion_sync && s.veh_wreck && s.world_sync);
        assert_eq!(s.passenger_seats, 1);
        assert!(s.passenger_stay);
        assert_eq!(s.passenger_flag, 184);
        assert_eq!(s.personal_dir, "");
        assert!(s.personal_pages);
        assert_eq!(s.theme, "");
        assert!(!s.traffic_sync && !s.parked_sync);
        assert_eq!(s.traffic_max, 12);
        assert_eq!(s.parked_max, 16);
        assert!(close(s.traffic_radius, 150.0));
        assert!(!s.sync_scoreboard);
        assert_eq!(s.scoreboard_key, K_VK_F4);
        assert!(s.net_batch && s.net_quant && s.net_session_token);
        assert_eq!(s.max_dgram_bytes, 1200);
        assert_eq!(
            l.phone,
            Phone {
                off: true,
                put_away: false,
                action: K_DEFAULT_PHONE_ACTION,
                action_on: true,
                keys: vec![b'T' as i32],
            }
        );
        assert!(!l.trace.enabled);
        assert!(l.trace.legacy_log);
        assert_eq!(l.trace.min_level, trace::Level::Info);
        assert_eq!(l.trace.snapshot_hz, 0);
        assert!(!l.trace.csv_compat);
        assert_eq!(l.trace.file, "C:\\vimp\\vimp-DESKTOP-1.trace.jsonl");
        assert_eq!(m.trace_cfg.len(), 1);
        assert_eq!(m.trace_cfg[0].0, l.trace);
        assert_eq!(m.trace_cfg[0].1, "vimp-DESKTOP-1");
        assert_eq!(m.clock_calls, 1);
        assert_eq!(m.console_lines.len(), 15);
        assert_eq!(m.console_lines[0], "sync: motion_timeline 1, sync_log 1, observe 0");
        assert_eq!(
            m.console_lines[1],
            "settings: server 127.0.0.1:7788, name 'DESKTOP-1', model 0x32EDCFD0174003E8, move lead, delay 70 ms (adaptive, up to 400 ms)"
        );
        assert_eq!(
            m.console_lines[2],
            "build: vimp.asi commit abc123, built Dec 25 2026 10:00:00; log vimp-DESKTOP-1.log"
        );
        assert_eq!(
            m.console_lines[3],
            "options: players_only 1, car_clear 4.0, car_snap 15.0, car_pull 2.0, ahead_ms 500, lead_ms 700, voice 1, debug 0, dev 0"
        );
        assert_eq!(
            m.console_lines[4],
            "rp-sync-v2: ahead_cap 1 (the server may change it: vimp_ahead_cap)"
        );
        assert_eq!(
            m.console_lines[5],
            "pause: pause_keep_running 1, pause_world_runs 1, pause_block 1; world: world_sweep 2 s within 300 m (players_only 1, empty_world 1)"
        );
        assert_eq!(
            m.console_lines[6],
            "npcs: npc_sync 0, npc_damage 1, npc_outfit 1, npc_react 1, npc_max 24, npc_radius 120 m, npc_rate 10, npc_show_max 64, npc_density 0.50"
        );
        assert_eq!(
            m.console_lines[7],
            "lead: rate_cap 1.15, lead_goal_min_m 5.0, blend_gain 2.0; a copy is never slid, only placed when a gap lasts"
        );
        assert_eq!(
            m.console_lines[8],
            "placing: car_snap_lift 0.30, car_snap_lift_moving 0.05"
        );
        assert_eq!(
            m.console_lines[9],
            "anim options: ped_guard 1, enter_anim 1, enter_keep 1, leave_flags 1, jump_mode 23, jump_vz 2.5, jump_hold_ms 800, duck_sync 1, climb_sync 1, jack_guard 1"
        );
        assert_eq!(m.console_lines[10], "jack options: jack_sync 1, jacked_leave 0");
        assert_eq!(
            m.console_lines[11],
            "duck options: the crouch button, checked by the head; duck_drop_m 0.28"
        );
        assert_eq!(
            m.console_lines[12],
            "port options: pending_guard 1, veh_state 1, veh_look 1, veh_parts 1, veh_burnout 1, veh_lights 1, outfit_sync 1, outfit_body 1, outfit_allow 1, outfit_mode 0"
        );
        assert_eq!(
            m.console_lines[13],
            "pvp options: copy_target 1, damage_sync 1, damage_by_me 1, hurt_apply 1, shot_sync 1, death_sync 1, aim_sync 1"
        );
        assert_eq!(m.console_lines[14], "gear options: body_weapons 1, point_key 0x42");
        assert!(m.log_open);
        assert!(m.log_bytes.starts_with("[09:05:07.042] sync: motion_timeline 1"));
    }

    #[test]
    fn names_env_log_install_key_and_scope() {
        let mut m = Mock::new();
        m.env("VIMP_NAME", "Dómasosoy");
        m.env("VIMP_SERVER", "10.0.0.1:9999");
        m.env("VIMP_PASSWORD", "secret");
        m.env("VIMP_LICENSE_KEY", "AbCdEf0123456789");
        let (b, l) = m.load();
        assert_eq!(l.settings.name, "Dómasosoy");
        assert_eq!(l.settings.server, "10.0.0.1:9999");
        assert_eq!(l.settings.password, "secret");
        assert_eq!(b.log_name, "vimp-Dmasosoy.log");
        assert_eq!(b.install_key, "AbCdEf0123456789");
        let scope =
            crate::filecache::hex(&crate::filecache::sha256(b"vimp-crash-origin-v1:10.0.0.1:9999"));
        assert_eq!(b.crash_log_scope, scope);
        assert_eq!(b.session_mark, "C:\\vimp\\vimp-Dmasosoy-sesion.txt");
        assert!(m.log_bytes.contains("name 'Dómasosoy'"));

        let mut m = Mock::new();
        m.env("VIMP_NAME", "!!!");
        let (b, _) = m.load();
        assert_eq!(b.log_name, "vimp.log");

        let mut m = Mock::new();
        m.env("VIMP_NAME", "A b-c_9");
        m.env("VIMP_LOG", "custom.log");
        let (b, l) = m.load();
        assert_eq!(b.log_name, "custom.log");
        assert_eq!(l.settings.name, "A b-c_9");
        assert_eq!(b.session_mark, "C:\\vimp\\custom-sesion.txt");

        let mut m = Mock::new();
        m.ini("log", "from-ini.log");
        m.ini("name", "Bob");
        let (b, _) = m.load();
        assert_eq!(b.log_name, "from-ini.log");
        assert_eq!(b.session_mark, "C:\\vimp\\from-ini-sesion.txt");
    }

    #[test]
    fn parser_helpers_edge_cases() {
        assert_eq!(atoi_c("  -42abc"), -42);
        assert_eq!(atoi_c("+7"), 7);
        assert_eq!(atoi_c("abc"), 0);
        assert_eq!(atoi_c("99999999999"), i32::MAX);
        assert_eq!(atoi_c("-99999999999"), i32::MIN);
        assert_eq!(atoi_c("2147483648"), i32::MAX);
        assert_eq!(atoi_c("-2147483648"), i32::MIN);
        assert_eq!(atof_c(" 2.5x"), 2.5);
        assert_eq!(atof_c("bad"), 0.0);
        assert_eq!(atof_c("-1e2"), -100.0);
        assert_eq!(strtoul_c("0x1A2B", 16), 0x1A2B);
        assert_eq!(strtoul_c("0X1A2B", 16), 0x1A2B);
        assert_eq!(strtoul_c("1A2B", 16), 0x1A2B);
        assert_eq!(strtoul_c("42", 10), 42);
        assert_eq!(strtoul_c("  -1", 10), u32::MAX);
        assert_eq!(strtoul_c("99999999999999", 10), u32::MAX);
        assert_eq!(strtoul_c("weird", 10), 0);
        assert_eq!(strtoull_hex("0x32EDCFD0174003E8"), 0x32EDCFD0174003E8);
        assert_eq!(strtoull_hex("ABCDEF"), 0xABCDEF);
        assert_eq!(strtoull_hex("zz"), 0);
        assert_eq!(strtoull_hex("-1"), u64::MAX);
        assert_eq!(strtoull_hex("ffffffffffffffffffff"), u64::MAX);
        let mut two = [0.0f32; 2];
        assert_eq!(parse_two_floats("3.5,-4", &mut two), 2);
        assert_eq!(two, [3.5, -4.0]);
        let mut two = [7.0f32; 2];
        assert_eq!(parse_two_floats(" 1e1 , 2", &mut two), 1);
        assert_eq!(two, [10.0, 7.0]);
        let mut two = [7.0f32; 2];
        assert_eq!(parse_two_floats("abc,2", &mut two), 0);
        assert_eq!(two, [7.0, 7.0]);
        let mut four = [9.0f32; 4];
        assert_eq!(parse_four_floats("1,2,3,4", &mut four), 4);
        assert_eq!(four, [1.0, 2.0, 3.0, 4.0]);
        let mut four = [-2283.9, -5936.5, 2.9, 0.0];
        assert_eq!(parse_four_floats("1,2", &mut four), 2);
        assert_eq!(four, [1.0, 2.0, 2.9, 0.0]);
        let mut four = [1.0f32; 4];
        assert_eq!(parse_four_floats("1,2,3,4,5", &mut four), 4);
        assert_eq!(four, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(parse_floats("", &mut four), 0);
        let mut two = [3.0f32; 2];
        assert_eq!(parse_two_floats("1 ,2", &mut two), 1);
        assert_eq!(two, [1.0, 3.0]);
    }

    #[test]
    fn model_phone_jump_place_and_at_rules() {
        let mut m = Mock::new();
        m.ini("model", "0x1234");
        let (_, l) = m.load();
        assert!(!l.settings.send_real_model);
        assert_eq!(l.settings.model, 0x1234);

        let mut m = Mock::new();
        m.ini("model", "");
        m.ini("fallback_model", "FF");
        let (_, l) = m.load();
        assert!(l.settings.send_real_model);
        assert_eq!(l.settings.model, 0xFF);

        let mut m = Mock::new();
        m.ini("model", "zz");
        let (_, l) = m.load();
        assert!(!l.settings.send_real_model);
        assert_eq!(l.settings.model, 0);

        let mut m = Mock::new();
        m.ini("jump_mode", "off");
        let (_, l) = m.load();
        assert_eq!(l.settings.jump_mode, -2);
        let mut m = Mock::new();
        m.ini("jump_mode", "-3");
        let (_, l) = m.load();
        assert_eq!(l.settings.jump_mode, -3);
        let mut m = Mock::new();
        m.ini("jump_mode", "27");
        let (_, l) = m.load();
        assert_eq!(l.settings.jump_mode, 1);

        for (v, want) in [("coords", 0), ("clear", 2), ("weird", 1)] {
            let mut m = Mock::new();
            m.ini("jump_place", v);
            let (_, l) = m.load();
            assert_eq!(l.settings.jump_place, want);
        }

        let mut m = Mock::new();
        m.ini("autotest_at", "here");
        let (_, l) = m.load();
        assert!(!l.settings.autotest_teleport);
        assert_eq!(l.settings.autotest_at, K_AUTOTEST_AT);
        let mut m = Mock::new();
        m.ini("autotest_at", "1,2");
        let (_, l) = m.load();
        assert!(!l.settings.autotest_teleport);
        assert_eq!(l.settings.autotest_at, [1.0, 2.0, 2.9, 0.0]);
        let mut m = Mock::new();
        m.ini("autotest_at", "1,2,3");
        let (_, l) = m.load();
        assert!(l.settings.autotest_teleport);
        assert_eq!(l.settings.autotest_at, [1.0, 2.0, 3.0, 0.0]);
        let mut m = Mock::new();
        m.ini("autotest_at", "nope");
        let (_, l) = m.load();
        assert!(!l.settings.autotest_teleport);
        assert_eq!(l.settings.autotest_at, K_AUTOTEST_AT);

        let mut m = Mock::new();
        m.ini("disable_phone", "0");
        let (_, l) = m.load();
        assert!(!l.phone.off && !l.phone.put_away);
        let mut m = Mock::new();
        m.ini("disable_phone", "2");
        let (_, l) = m.load();
        assert!(l.phone.off && l.phone.put_away);

        let mut m = Mock::new();
        m.ini("phone_action", "0x1F");
        let (_, l) = m.load();
        assert!(l.phone.action_on);
        assert_eq!(l.phone.action, 0x1F);
        let mut m = Mock::new();
        m.ini("phone_action", "42");
        let (_, l) = m.load();
        assert_eq!(l.phone.action, 42);
        let mut m = Mock::new();
        m.ini("phone_action", "INPUT_FOO");
        let (_, l) = m.load();
        assert!(l.phone.action_on);
        assert_eq!(l.phone.action, crate::gamescripts::joaat("INPUT_FOO"));
        let mut m = Mock::new();
        m.ini("phone_action", "-1");
        let (_, l) = m.load();
        assert!(!l.phone.action_on);
        assert_eq!(l.phone.action, K_DEFAULT_PHONE_ACTION);
        let mut m = Mock::new();
        m.ini("phone_action", "none");
        let (_, l) = m.load();
        assert!(!l.phone.action_on);
        assert_eq!(l.phone.action, K_DEFAULT_PHONE_ACTION);
        let mut m = Mock::new();
        m.ini("phone_action", "");
        let (_, l) = m.load();
        assert!(!l.phone.action_on);
        assert_eq!(l.phone.action, K_DEFAULT_PHONE_ACTION);

        let mut m = Mock::new();
        m.ini("phone_key", "N,F3,none,x");
        let (_, l) = m.load();
        assert_eq!(l.phone.keys, vec![b'N' as i32, 0x72, b'X' as i32]);
        let mut m = Mock::new();
        m.ini("phone_key", "");
        let (_, l) = m.load();
        assert!(l.phone.keys.is_empty());
    }

    fn full_mock() -> Mock {
        let mut m = Mock::new();
        let entries = [
            ("server", "example:7788"),
            ("name", "Alice"),
            ("password", "pw"),
            ("model", "ABCDEF"),
            ("probe", "1"),
            ("mirror", "1"),
            ("mirror_delay_ms", "2500"),
            ("mirror_offset", "3.5,-4"),
            ("mirror_vehicle_offset", "6,1"),
            ("record", "1"),
            ("jump_mode", "test"),
            ("disable_phone", "2"),
            ("phone_action", "0x1A2B"),
            ("phone_key", "N, F3 ,bad,x"),
            ("debug", "1"),
            ("prompt_debug", "1"),
            ("scripts", "0"),
            ("js", "1"),
            ("cs", "1,example:7788"),
            ("server_keys", "0"),
            ("voice", "0"),
            ("voice_key", "CAPSLOCK"),
            ("voice_mode", "listen"),
            ("voice_volume", "0.5"),
            ("mic_gain", "2.5"),
            ("voice_vad", "0.1"),
            ("voice_input_device", "in1"),
            ("voice_output_device", "out1"),
            ("voice_test_tone", "1"),
            ("autotest", "1"),
            ("observe", "1"),
            ("car_clear", "6.5"),
            ("clear_world_every", "12"),
            ("car_snap_lift", "2"),
            ("car_snap_lift_moving", "-1"),
            ("players_only", "0"),
            ("autotest_bump", "1"),
            ("car_lift", "99"),
            ("autotest_car", "1"),
            ("autotest_enter", "1"),
            ("car_try", "ray"),
            ("car_ray_flags", "-1"),
            ("autotest_weapon", "1"),
            ("autotest_tp", "1"),
            ("autotest_sweep", "1"),
            ("top_cam", "12"),
            ("vista", "1"),
            ("sweep_node", "0"),
            ("jump_place", "coords"),
            ("autotest_at", "1,2,3,4"),
            ("lead_ms", "900"),
            ("min_rate", "0.6"),
            ("task_ms", "50"),
            ("ahead_ms", "600"),
            ("aim_face", "0"),
            ("max_rate", "1.3"),
            ("rate_cap", "-2"),
            ("blend_gain", "99"),
            ("lead_goal_min_m", "-5"),
            ("ahead_cap", "0"),
            ("walk_catchup", "9"),
            ("stop_ahead", "0"),
            ("stop_slide", "5"),
            ("stand_turn", "0"),
            ("stand_heading_deg", "90"),
            ("jump_turn_pause_ms", "9999"),
            ("stand_turn_dps", "10"),
            ("path_aim", "0"),
            ("straight_turn_deg", "1"),
            ("trim_max_m", "1"),
            ("debug_key", "none"),
            ("ped_guard", "0"),
            ("order_budget", "999"),
            ("enter_anim", "0"),
            ("enter_no_jack", "0"),
            ("enter_lock_door", "0"),
            ("enter_keep", "0"),
            ("leave_flags", "0"),
            ("jump_vz", "4.5"),
            ("jump_vz_air", "99"),
            ("jump_hold_ms", "50"),
            ("stance_sync", "1"),
            ("duck_sync", "0"),
            ("climb_sync", "0"),
            ("copy_hit_guard", "0"),
            ("melee_at_us", "1"),
            ("melee_npc", "0"),
            ("respawn_ms", "9999"),
            ("copy_health_floor", "-1"),
            ("personal_dir", "per"),
            ("personal_pages", "0"),
            ("theme", "night"),
            ("empty_world", "0"),
            ("conn_lost_after", "999"),
            ("conn_lost_countdown", "0"),
            ("melee_blame", "0"),
            ("melee_react", "0"),
            ("car_park", "0"),
            ("car_copies_max", "9999"),
            ("explosion_sync", "0"),
            ("veh_wreck", "0"),
            ("world_sync", "0"),
            ("traffic_max", "99"),
            ("parked_max", "0"),
            ("traffic_radius", "999"),
            ("sync_scoreboard", "1"),
            ("scoreboard_key", "none"),
            ("net_batch", "0"),
            ("net_quant", "0"),
            ("net_session_token", "0"),
            ("max_dgram_bytes", "50"),
            ("log_upload", "0"),
            ("crash_log", "0"),
            ("hang_log_ms", "50"),
            ("log_upload_previous", "0"),
            ("log_previous_kb", "1"),
            ("pause_keep_running", "0"),
            ("npc_damage", "0"),
            ("npc_outfit", "0"),
            ("carry_sync", "0"),
            ("npc_react", "0"),
            ("npc_outfit_fallback", "0"),
            ("npc_outfit_ref", "9"),
            ("npc_max", "99"),
            ("npc_radius", "1"),
            ("npc_rate", "99"),
            ("npc_show_max", "999"),
            ("npc_density", "9"),
            ("pause_world_runs", "0"),
            ("pause_block", "0"),
            ("pause_hide_hud", "0"),
            ("world_sweep", "-5"),
            ("world_sweep_radius", "1"),
            ("weapon_drop_key", "Z"),
            ("weapon_pickup_key", "none"),
            ("passenger_key", "0"),
            ("map_key", "UP"),
            ("map_show_s", "99"),
            ("map_lift", "999"),
            ("map_lift_vehicle", "300"),
            ("passenger_seats", "max"),
            ("passenger_stay", "0"),
            ("passenger_flag", "9999"),
            ("crouch_probe", "0"),
            ("input_gait", "0"),
            ("vault_detect", "0"),
            ("run_horizon", "0"),
            ("climb_follow", "0"),
            ("task_probe", "0"),
            ("body_points_all", "0"),
            ("duck_drop_m", "9"),
            ("pad", "xinput"),
            ("jack_guard", "0"),
            ("jack_sync", "0"),
            ("jacked_leave", "3"),
            ("pending_guard", "watch"),
            ("veh_state", "0"),
            ("veh_look", "0"),
            ("veh_parts", "0"),
            ("veh_burnout", "0"),
            ("veh_lights", "0"),
            ("body_weapons", "0"),
            ("look_sync", "0"),
            ("point_key", "Z"),
            ("outfit_piece", "0"),
            ("outfit_edit", "0"),
            ("outfit_sync", "0"),
            ("outfit_body", "9"),
            ("outfit_allow", "0"),
            ("outfit_mode", "9"),
            ("outfit_ref", "9"),
            ("copy_target", "0"),
            ("damage_sync", "0"),
            ("damage_by_me", "9"),
            ("hurt_apply", "0"),
            ("shot_sync", "0"),
            ("shot_vehicle", "0"),
            ("death_sync", "0"),
            ("aim_sync", "0"),
            ("aim_extrap_ms", "999"),
            ("tag_height", "2.5"),
            ("delay_ms", "100"),
            ("adaptive_delay", "0"),
            ("delay_max_ms", "50"),
            ("delay_stall_ms", "-5"),
            ("teleport_m", "9"),
            ("ladder_sync", "0"),
            ("error_blend_ms", "9999"),
            ("ped_run_on_ms", "9999"),
            ("dev", "1"),
            ("trace_file", "trace.jsonl"),
            ("trace_legacy_log", "0"),
            ("trace_level", "warn"),
        ];
        for (k, v) in entries {
            m.ini(k, v);
        }
        m
    }

    #[test]
    fn full_settings_parse_and_clamps() {
        let mut m = full_mock();
        let (b, l) = m.load();
        let s = &l.settings;
        assert_eq!(s.server, "example:7788");
        assert_eq!(s.name, "Alice");
        assert_eq!(s.password, "pw");
        assert_eq!(s.model, 0xABCDEF);
        assert!(!s.send_real_model);
        assert!(s.probe && s.mirror && s.record && s.autotest && s.observe && s.observe_move);
        assert_eq!(s.mirror_delay_ms, 2500);
        assert_eq!(s.mirror_offset, [3.5, -4.0]);
        assert_eq!(s.mirror_veh_offset, [6.0, 1.0]);
        assert_eq!(s.jump_mode, -1);
        assert_eq!(s.debug_key, K_VK_F11);
        assert!(l.phone.off && l.phone.put_away && l.phone.action_on);
        assert_eq!(l.phone.action, 0x1A2B);
        assert_eq!(l.phone.keys, vec![78, 0x72, 88]);
        assert!(s.debug && s.prompt_debug);
        assert!(!s.scripts && s.js);
        assert_eq!(s.cs, "1,example:7788");
        assert!(!s.server_keys && !s.voice);
        assert_eq!(s.voice_key, 0x14);
        assert_eq!(s.voice_mode, voice::Mode::Listen);
        assert_eq!(s.voice_volume, 0.5);
        assert_eq!(s.mic_gain, 2.5);
        assert!(close(s.vad_level, 0.1));
        assert_eq!(s.voice_in, "in1");
        assert_eq!(s.voice_out, "out1");
        assert!(s.voice_test_tone);
        assert_eq!(s.car_clear, 6.5);
        assert_eq!(s.clear_world_every, 12);
        assert_eq!(s.car_snap_lift, 1.0);
        assert_eq!(s.car_snap_lift_moving, 0.0);
        assert!(!s.players_only && s.autotest_bump);
        assert_eq!(s.car_lift, 10.0);
        assert!(s.autotest_car && s.autotest_enter);
        assert_eq!(s.car_try, "ray");
        assert_eq!(s.car_ray_flags, -1);
        assert!(s.autotest_weapon && s.autotest_tp && s.autotest_sweep);
        assert_eq!(s.top_cam, 12.0);
        assert!(s.vista);
        assert!(!s.sweep_node);
        assert_eq!(s.jump_place, 0);
        assert_eq!(s.autotest_at, [1.0, 2.0, 3.0, 4.0]);
        assert!(s.autotest_teleport);
        assert_eq!(s.lead_ms, 900);
        assert!(close(s.min_rate, 0.6));
        assert_eq!(s.task_ms, 50);
        assert_eq!(s.ahead_ms, 600);
        assert!(!s.aim_face);
        assert!(close(s.max_rate, 1.3));
        assert_eq!(s.rate_cap, 0.0);
        assert_eq!(s.blend_gain, 20.0);
        assert_eq!(s.lead_goal_min_m, 0.0);
        assert!(!s.ahead_cap);
        assert_eq!(s.walk_catchup, 3.0);
        assert!(!s.stop_ahead);
        assert_eq!(s.stop_slide, 2.0);
        assert!(!s.stand_turn);
        assert_eq!(s.stand_heading_deg, 45.0);
        assert_eq!(s.jump_turn_pause_ms, 2000);
        assert_eq!(s.stand_turn_dps, 30.0);
        assert!(!s.path_aim);
        assert_eq!(s.straight_turn_deg, 2.0);
        assert!(close(s.trim_max_m, 0.05));
        assert!(!s.ped_guard);
        assert_eq!(s.order_budget, 256);
        assert!(!s.enter_anim && !s.enter_no_jack && !s.enter_lock_door && !s.enter_keep);
        assert_eq!(s.leave_flags, 0);
        assert_eq!(s.jump_vz, 4.5);
        assert_eq!(s.jump_vz_air, 10.0);
        assert_eq!(s.jump_hold_ms, 100);
        assert!(!s.duck_sync && !s.climb_sync);
        assert!(!s.copy_hit_guard && s.melee_at_us && !s.melee_npc);
        assert_eq!(s.respawn_ms, 1500);
        assert_eq!(s.copy_health_floor, 0);
        assert_eq!(s.personal_dir, "per");
        assert!(!s.personal_pages);
        assert_eq!(s.theme, "night");
        assert!(!s.empty_world);
        assert_eq!(s.conn_lost_after_ms, 60000);
        assert_eq!(s.conn_lost_seconds, 1);
        assert!(!s.melee_blame);
        assert_eq!(s.melee_react, 0);
        assert!(!s.car_park);
        assert_eq!(s.car_copies_max, 500);
        assert!(!s.explosion_sync && !s.veh_wreck && !s.world_sync);
        assert_eq!(s.traffic_max, 48);
        assert_eq!(s.parked_max, 1);
        assert_eq!(s.traffic_radius, 300.0);
        assert!(s.sync_scoreboard);
        assert_eq!(s.scoreboard_key, 0);
        assert!(!s.net_batch && !s.net_quant && !s.net_session_token);
        assert_eq!(s.max_dgram_bytes, 512);
        assert!(!s.log_upload && !s.crash_log && !s.log_upload_previous);
        assert_eq!(s.hang_log_ms, 1000);
        assert_eq!(s.log_previous_kb, 16);
        assert!(!s.pause_keep_running && !s.pause_world_runs && !s.pause_block && !s.pause_hide_hud);
        assert!(!s.npc_damage && !s.npc_outfit && !s.carry_sync && !s.npc_react);
        assert!(!s.npc_outfit_fallback);
        assert_eq!(s.npc_outfit_ref, 2);
        assert_eq!(s.npc_max, 64);
        assert_eq!(s.npc_radius, 20.0);
        assert_eq!(s.npc_rate, 20);
        assert_eq!(s.npc_show_max, 256);
        assert_eq!(s.npc_density, 1.0);
        assert_eq!(s.world_sweep, 0);
        assert_eq!(s.world_sweep_radius, 50.0);
        assert_eq!(s.weapon_drop_key, b'Z' as i32);
        assert_eq!(s.weapon_pickup_key, 0);
        assert_eq!(s.passenger_key, b'0' as i32);
        assert_eq!(s.map_key, 0x26);
        assert_eq!(s.map_show_ms, 60000);
        assert_eq!(s.map_lift, 600);
        assert!(s.map_lift_vehicle);
        assert_eq!(s.map_lift_car, 300);
        assert_eq!(s.passenger_seats, 0);
        assert!(!s.passenger_stay);
        assert_eq!(s.passenger_flag, 1000);
        assert!(!s.crouch_probe && !s.input_gait && !s.vault_detect && !s.run_horizon);
        assert_eq!(s.climb_follow, 0);
        assert!(!s.task_probe && !s.body_points_all);
        assert_eq!(s.duck_drop_m, 0.80);
        assert_eq!(s.pad, "xinput");
        assert!(!s.jack_guard && !s.jack_sync);
        assert_eq!(s.jacked_leave, 3);
        assert_eq!(s.pending_guard, 2);
        assert!(!s.veh_state && !s.veh_look && !s.veh_parts && !s.veh_burnout && !s.veh_lights);
        assert!(!s.body_weapons && !s.look_sync);
        assert_eq!(s.point_key, b'Z' as i32);
        assert!(!s.outfit_piece && !s.outfit_edit && !s.outfit_sync && !s.outfit_allow);
        assert_eq!(s.outfit_body, 2);
        assert_eq!(s.outfit_mode, 2);
        assert_eq!(s.outfit_ref, 2);
        assert!(!s.copy_target && !s.damage_sync && !s.shot_sync && !s.shot_vehicle);
        assert!(!s.death_sync && !s.aim_sync);
        assert_eq!(s.damage_by_me, 2);
        assert_eq!(s.hurt_apply, 0);
        assert_eq!(s.aim_extrap_ms, 250);
        assert_eq!(s.tag_height, 2.5);
        assert_eq!(s.delay_ms, 100);
        assert!(!s.adaptive_delay);
        assert_eq!(s.delay_max_ms, 100);
        assert_eq!(s.delay_stall_ms, 0);
        assert_eq!(s.teleport_m, 9.0);
        assert!(!s.ladder_sync);
        assert_eq!(s.error_blend_ms, 1000);
        assert_eq!(s.ped_run_on_ms, 250);
        assert!(s.dev);
        assert_eq!(b.log_name, "vimp-Alice.log");
        assert_eq!(
            l.trace,
            trace::Options {
                enabled: true,
                file: "C:\\vimp\\trace.jsonl".to_string(),
                legacy_log: false,
                min_level: trace::Level::Warn,
                snapshot_hz: 2,
                csv_compat: true,
            }
        );
        assert_eq!(m.trace_cfg.len(), 1);
        assert_eq!(m.trace_cfg[0].1, "vimp-Alice");
    }

    #[test]
    fn full_settings_log_lines() {
        let mut m = full_mock();
        let _ = m.load();
        assert_eq!(m.console_lines.len(), 16);
        assert_eq!(
            m.console_lines[0],
            "trace: C:\\vimp\\trace.jsonl (legacy_log 0, level warn, snapshot_hz 2, csv 1)"
        );
        assert_eq!(
            m.console_lines[1],
            "sync: motion_timeline 1, sync_log 1, observe 1 (moves us beside the remote player)"
        );
        assert_eq!(
            m.console_lines[2],
            "settings: server example:7788, name 'Alice', model 0x0000000000ABCDEF, move lead, delay 100 ms"
        );
        assert_eq!(
            m.console_lines[3],
            "build: vimp.asi commit abc123, built Dec 25 2026 10:00:00; log vimp-Alice.log"
        );
        assert_eq!(
            m.console_lines[4],
            "options: players_only 0, car_clear 6.5, car_snap 15.0, car_pull 2.0, ahead_ms 600, lead_ms 900, voice 0, debug 1, dev 1"
        );
        assert_eq!(
            m.console_lines[5],
            "rp-sync-v2: ahead_cap 0 (the server may change it: vimp_ahead_cap)"
        );
        assert_eq!(
            m.console_lines[6],
            "pause: pause_keep_running 0, pause_world_runs 0, pause_block 0; world: world_sweep 0 s within 50 m (players_only 0, empty_world 0)"
        );
        assert_eq!(
            m.console_lines[7],
            "npcs: npc_sync 0, npc_damage 0, npc_outfit 0, npc_react 0, npc_max 64, npc_radius 20 m, npc_rate 20, npc_show_max 256, npc_density 1.00"
        );
        assert_eq!(
            m.console_lines[8],
            "lead: rate_cap 0.00, lead_goal_min_m 0.0, blend_gain 20.0; a copy is never slid, only placed when a gap lasts"
        );
        assert_eq!(
            m.console_lines[9],
            "placing: car_snap_lift 1.00, car_snap_lift_moving 0.00"
        );
        assert_eq!(
            m.console_lines[10],
            "anim options: ped_guard 0, enter_anim 0, enter_keep 0, leave_flags 0, jump_mode -1, jump_vz 4.5, jump_hold_ms 100, duck_sync 0, climb_sync 0, jack_guard 0"
        );
        assert_eq!(
            m.console_lines[11],
            "jack options: jack_sync 0, jacked_leave 3"
        );
        assert_eq!(
            m.console_lines[12],
            "duck options: the crouch button, checked by the head; duck_drop_m 0.80"
        );
        assert_eq!(
            m.console_lines[13],
            "port options: pending_guard watch, veh_state 0, veh_look 0, veh_parts 0, veh_burnout 0, veh_lights 0, outfit_sync 0, outfit_body 2, outfit_allow 0, outfit_mode 2"
        );
        assert_eq!(
            m.console_lines[14],
            "pvp options: copy_target 0, damage_sync 0, damage_by_me 2, hurt_apply 0, shot_sync 0, death_sync 0, aim_sync 0"
        );
        assert_eq!(m.console_lines[15], "gear options: body_weapons 0, point_key 0x5A");
    }

    #[test]
    fn dev_gate_drops_and_logs() {
        let mut m = Mock::new();
        for (k, v) in [
            ("mirror", "1"),
            ("probe", "1"),
            ("record", "1"),
            ("autotest", "1"),
            ("observe", "1"),
            ("vista", "1"),
            ("voice_test_tone", "1"),
            ("top_cam", "3"),
            ("jump_mode", "test"),
        ] {
            m.ini(k, v);
        }
        let (_, l) = m.load();
        let s = &l.settings;
        assert!(
            !s.mirror
                && !s.probe
                && !s.record
                && !s.autotest
                && !s.observe
                && !s.vista
                && !s.voice_test_tone
        );
        assert_eq!(s.top_cam, 0.0);
        assert_eq!(s.jump_mode, 5);
        assert_eq!(
            m.console_lines[0],
            "dev tools off: ignoring mirror=1 probe=1 record=1 autotest=1 observe=1 vista=1 voice_test_tone=1 top_cam jump_mode=test (set dev=1 to use them)"
        );
        assert_eq!(
            m.console_lines[1],
            "sync: motion_timeline 1, sync_log 1, observe 0"
        );
        assert_eq!(m.console_lines.len(), 16);
        assert!(!l.trace.enabled);
        assert!(l.trace.csv_compat);
        assert_eq!(l.trace.file, "C:\\vimp\\vimp-DESKTOP-1.trace.jsonl");

        let mut m = Mock::new();
        m.ini("sync_stats", "1");
        let (_, l) = m.load();
        assert!(l.settings.observe && !l.settings.observe_move);
        assert_eq!(
            m.console_lines[0],
            "sync: motion_timeline 1, sync_log 1, observe 1 (sync_stats: measures only)"
        );
        assert!(!m.console_lines.iter().any(|x| x.starts_with("dev tools off")));

        let mut m = Mock::new();
        m.ini("observe", "1");
        m.ini("sync_stats", "1");
        let (_, l) = m.load();
        assert!(l.settings.observe && !l.settings.observe_move);
        assert_eq!(
            m.console_lines[0],
            "dev tools off: ignoring observe=1 (set dev=1 to use them)"
        );
        assert_eq!(
            m.console_lines[1],
            "sync: motion_timeline 1, sync_log 1, observe 1 (sync_stats: measures only)"
        );

        let mut m = Mock::new();
        m.ini("dev", "1");
        m.ini("sync_stats", "1");
        m.ini("observe", "1");
        let (_, l) = m.load();
        assert!(l.settings.observe && l.settings.observe_move);
        assert_eq!(
            m.console_lines[0],
            "trace: C:\\vimp\\vimp-DESKTOP-1.trace.jsonl (legacy_log 1, level info, snapshot_hz 0, csv 0)"
        );
        assert_eq!(
            m.console_lines[1],
            "sync: motion_timeline 1, sync_log 1, observe 1 (moves us beside the remote player)"
        );
    }

    #[test]
    fn trace_options_and_duck_warning_lines() {
        let mut m = Mock::new();
        m.ini("dev", "1");
        m.ini("debug", "1");
        m.ini("trace", "");
        m.ini("trace_snapshot_hz", "-5");
        let (_, l) = m.load();
        assert!(l.trace.enabled);
        assert_eq!(l.trace.snapshot_hz, 2);
        assert_eq!(l.trace.min_level, trace::Level::Info);
        assert_eq!(l.trace.file, "C:\\vimp\\vimp-DESKTOP-1.trace.jsonl");
        assert!(l.trace.legacy_log);
        assert!(!l.trace.csv_compat);
        assert_eq!(
            m.console_lines[0],
            "trace: C:\\vimp\\vimp-DESKTOP-1.trace.jsonl (legacy_log 1, level info, snapshot_hz 2, csv 0)"
        );

        let mut m = Mock::new();
        m.ini("dev", "1");
        m.ini("trace_level", "error");
        m.ini("trace_snapshot_hz", "-5");
        m.ini("trace_csv", "1");
        m.ini("duck_detect", "1");
        m.ini("duck_height", "");
        let (_, l) = m.load();
        assert!(l.trace.enabled);
        assert_eq!(l.trace.min_level, trace::Level::Error);
        assert_eq!(l.trace.snapshot_hz, 0);
        assert!(l.trace.csv_compat);
        assert_eq!(
            m.console_lines[0],
            "trace: C:\\vimp\\vimp-DESKTOP-1.trace.jsonl (legacy_log 1, level error, snapshot_hz 0, csv 1)"
        );
        let duck_idx = m
            .console_lines
            .iter()
            .position(|x| x.starts_with("duck options: the crouch"))
            .unwrap();
        assert_eq!(
            m.console_lines[duck_idx + 1],
            "duck options: duck_detect and duck_height in vimp.ini are no longer read: the crouch button, checked by the head, always tells a crouch"
        );

        let mut m = Mock::new();
        m.ini("dev", "1");
        m.ini("trace", "0");
        m.ini("duck_height", "5");
        let (_, l) = m.load();
        assert!(!l.trace.enabled);
        assert_eq!(m.trace_cfg.len(), 1);
        assert!(!m.trace_cfg[0].0.enabled);
        assert!(!m.console_lines.iter().any(|x| x.starts_with("trace:")));
        assert!(m
            .console_lines
            .iter()
            .any(|x| x.starts_with("duck options: duck_detect and duck_height")));
        assert_eq!(
            m.console_lines[0],
            "sync: motion_timeline 1, sync_log 1, observe 0"
        );

        let mut m = Mock::new();
        m.ini("dev", "1");
        m.ini("trace_level", "debug");
        let (_, l) = m.load();
        assert_eq!(l.trace.min_level, trace::Level::Debug);
        m.ini("trace_level", "wat");
        let (_, l) = m.load();
        assert_eq!(l.trace.min_level, trace::Level::Info);
        assert!(m.console_lines[16].contains("level wat"));
    }
}
