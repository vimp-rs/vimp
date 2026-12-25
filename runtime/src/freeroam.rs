use crate::freeroam_handoff::StoryHandoff;

pub const K_PROLOGUE: u32 = 0xF024_C932;
pub const K_STORY_PAST_PROLOGUE: u32 = 0x02FF_4AE9;
pub const K_MISSIONS_SCRIPT: u32 = 0x71BD_9CF7;
pub const K_OURS_SCRIPT: u32 = 0x5B5E_EFFE;
pub const K_MISSION_RANGE: f32 = 120.0;

pub const K_BLIP_POOL_SITE: u64 = 0x00C1_C166;
pub const K_BLIP_POOL: u64 = 0x07BC_6828;
pub const K_BLIP_POOL_SITE_BYTES: [u8; 7] = [0x48, 0x8B, 0x0D, 0xBB, 0xA6, 0xFA, 0x06];
pub const K_BLIP_SIZE: u32 = 336;
pub const K_BLIP_TYPE: u32 = 136;
pub const K_BLIP_STYLE_COUNT: u32 = 68;
pub const K_BLIP_STYLES: u32 = 72;
pub const K_BLIP_ID: u32 = 320;
pub const K_BLIP_REMOVING: u32 = 330;
pub const K_STYLE_MISSION: u32 = 0x63B8_3205;
pub const K_STYLE_TIMED: u32 = 0x50A1_2A3A;
pub const K_MODIFIER_MISSION: u32 = 0x847B_687A;
pub const K_MODIFIER_HIDDEN: u32 = 0xB946_AEF0;

pub const K_PLACES_SIZE: u64 = 0x09E2_5070;
pub const K_PLACES_GROUPS: u64 = 0x09E2_5078;
pub const K_PLACES_SIZE_SITE: u64 = 0x02F0_4FE9;
pub const K_PLACES_GROUPS_SITE: u64 = 0x02F0_4FF6;
pub const K_PLACES_SIZE_SITE_BYTES: [u8; 6] = [0x8B, 0x15, 0x81, 0x00, 0xF2, 0x06];
pub const K_PLACES_GROUPS_SITE_BYTES: [u8; 7] = [0x48, 0x8B, 0x05, 0x7B, 0x00, 0xF2, 0x06];
pub const K_PLACE_GROUP_SIZE: u32 = 0xD10;
pub const K_PLACE_SIZE: u32 = 0xD0;
pub const K_PLACE_CATEGORY: u32 = 0x10;
pub const K_PLACE_FLAGS: u32 = 0x18;
pub const K_CATEGORY_PARENT: u32 = 8;
pub const K_CATEGORY_MISSIONS: u32 = 0xBD25_5B9F;
pub const K_CATEGORY_SIDE_JOBS: u32 = 0x86E9_2294;

pub trait Host {
    fn ini_string(&mut self, key: &str, default: &str) -> String;
    fn log(&mut self, line: &str);
    fn set_step(&mut self, step: &str);
    fn send_info(&mut self, now: u64);
    fn set_ped_density(&mut self, value: f32);
    fn set_scenario_ped_density(&mut self, value: f32);
    fn set_vehicle_density(&mut self, value: f32);
    fn set_random_vehicle_density(&mut self, value: f32);
    fn set_parked_vehicle_density(&mut self, value: f32);
    fn loading_screen_active(&mut self) -> bool;
    fn screen_faded_in(&mut self) -> bool;
    fn ped_valid(&mut self, me: u64) -> bool;
    fn thread_iterator_reset(&mut self);
    fn thread_iterator_next(&mut self) -> i32;
    fn thread_hash(&mut self, id: i32) -> u32;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn terminate_thread(&mut self, id: i32);
    fn set_max_wanted_level(&mut self, level: i32);
    fn clear_player_wanted_level(&mut self, me: u64);
    fn render_script_cams(&mut self, on: bool);
    fn clear_ped_tasks_immediately(&mut self, me: u64);
    fn freeze_entity_position(&mut self, me: u64, freeze: bool);
    fn set_entity_coords_no_offset(&mut self, me: u64, at: [f32; 3]);
    fn set_entity_heading(&mut self, me: u64, heading: f32);
    fn player_index(&mut self) -> i32;
    fn start_player_teleport(&mut self, player: i32, at: [f32; 3], heading: f32);
    fn game_base(&mut self) -> u64;
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn read_u8(&mut self, addr: u64) -> Option<u8>;
    fn read_u32(&mut self, addr: u64) -> Option<u32>;
    fn read_u64(&mut self, addr: u64) -> Option<u64>;
    fn interlocked_and(&mut self, addr: u64, mask: u32) -> Option<u32>;
    fn committed_span(&mut self, addr: u64) -> Option<u64>;
    fn blip_coords(&mut self, id: i32) -> [f32; 3];
    fn blip_add_modifier(&mut self, id: i32, modifier: u32) -> bool;
}

fn c_isspace(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

fn float_prefix(text: &str) -> Option<(f32, usize)> {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() && c_isspace(b[i]) {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let int_start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut any = i > int_start;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let frac_start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        any = any || i > frac_start;
    }
    if !any {
        return None;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let save = i;
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let exp_start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_start {
            i = save;
        }
    }
    let value = text[start..i].parse::<f32>().ok()?;
    Some((value, i))
}

fn floats(text: &str) -> Vec<f32> {
    let mut out = Vec::new();
    let mut p = 0usize;
    let bytes = text.as_bytes();
    while p < bytes.len() {
        let Some((value, used)) = float_prefix(&text[p..]) else {
            break;
        };
        out.push(value);
        p += used;
        while p < bytes.len() && (bytes[p] == b',' || bytes[p] == b' ') {
            p += 1;
        }
    }
    out
}

fn atoi_prefix(text: &str) -> i32 {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() && c_isspace(b[i]) {
        i += 1;
    }
    let mut negative = false;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        negative = b[i] == b'-';
        i += 1;
    }
    let mut value: i64 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        value = value
            .saturating_mul(10)
            .saturating_add(i64::from(b[i] - b'0'));
        i += 1;
    }
    if negative {
        value = -value;
    }
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

fn hex_prefix(text: &str) -> Option<(u64, usize)> {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() && c_isspace(b[i]) {
        i += 1;
    }
    let mut negative = false;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        negative = b[i] == b'-';
        i += 1;
    }
    if i + 2 < b.len()
        && b[i] == b'0'
        && (b[i + 1] == b'x' || b[i + 1] == b'X')
        && b[i + 2].is_ascii_hexdigit()
    {
        i += 2;
    }
    let digit_start = i;
    let mut value: u64 = 0;
    while i < b.len() {
        let d = match b[i] {
            b'0'..=b'9' => b[i] - b'0',
            b'a'..=b'f' => b[i] - b'a' + 10,
            b'A'..=b'F' => b[i] - b'A' + 10,
            _ => break,
        };
        value = value.wrapping_mul(16).wrapping_add(u64::from(d));
        i += 1;
    }
    if i == digit_start {
        return None;
    }
    if negative {
        value = value.wrapping_neg();
    }
    Some((value, i))
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    ok: bool,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Reader {
            data,
            pos: 0,
            ok: true,
        }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        if self.remaining() < N {
            self.ok = false;
            return None;
        }
        let mut out = [0u8; N];
        out.copy_from_slice(&self.data[self.pos..self.pos + N]);
        self.pos += N;
        Some(out)
    }

    fn u8(&mut self) -> u8 {
        self.take::<1>().map(|b| b[0]).unwrap_or(0)
    }

    fn u16(&mut self) -> u16 {
        self.take::<2>().map(u16::from_le_bytes).unwrap_or(0)
    }

    fn u64(&mut self) -> u64 {
        self.take::<8>().map(u64::from_le_bytes).unwrap_or(0)
    }

    fn f32(&mut self) -> f32 {
        self.take::<4>().map(f32::from_le_bytes).unwrap_or(0.0)
    }
}

#[derive(Debug, Clone)]
pub struct Freeroam {
    loaded: bool,
    on: bool,
    wanted: bool,
    peds: f32,
    cars: f32,
    kill: Vec<u32>,
    have_local_spawn: bool,
    spawn: [f32; 4],
    answered: bool,
    server_spawn: bool,
    last_ask: u64,
    asks: i32,
    ready_since: u64,
    last_try: u64,
    tries: i32,
    placed: bool,
    last_scan: u64,
    threads: Vec<(i32, u32)>,
    killed: i32,
    kill_ms: i32,
    last_kill_pass: u64,
    last_kill: u64,
    intruder_since: u64,
    last_intruder_start: u64,
    last_intruder_ran: u64,
    story_handoff: StoryHandoff,
    blip_next: u64,
    blip_pass: i32,
    blip_hidden: i32,
    blip_fault: bool,
    mission_pass: i32,
    mission_off: i32,
    mission_fault: bool,
    story_at: Vec<[f32; 3]>,
    missions: i32,
    ped_since: u64,
    up_at: u64,
    reported: bool,
    not_up_said: bool,
    spawn_failed: bool,
    prologue_ended: i32,
    prologue_kept: i32,
    prologue_first: u64,
    ended_ids: Vec<i32>,
    last_wanted: u64,
}

impl Default for Freeroam {
    fn default() -> Self {
        Freeroam {
            loaded: false,
            on: false,
            wanted: false,
            peds: -1.0,
            cars: -1.0,
            kill: Vec::new(),
            have_local_spawn: false,
            spawn: [0.0; 4],
            answered: false,
            server_spawn: false,
            last_ask: 0,
            asks: 0,
            ready_since: 0,
            last_try: 0,
            tries: 0,
            placed: false,
            last_scan: 0,
            threads: Vec::new(),
            killed: 0,
            kill_ms: 0,
            last_kill_pass: 0,
            last_kill: 0,
            intruder_since: 0,
            last_intruder_start: 0,
            last_intruder_ran: 0,
            story_handoff: StoryHandoff::default(),
            blip_next: 0,
            blip_pass: 0,
            blip_hidden: 0,
            blip_fault: false,
            mission_pass: 0,
            mission_off: 0,
            mission_fault: false,
            story_at: Vec::new(),
            missions: 0,
            ped_since: 0,
            up_at: 0,
            reported: false,
            not_up_said: false,
            spawn_failed: false,
            prologue_ended: 0,
            prologue_kept: 0,
            prologue_first: 0,
            ended_ids: Vec::new(),
            last_wanted: 0,
        }
    }
}

impl Freeroam {
    pub fn new() -> Self {
        Freeroam::default()
    }

    pub fn on(&self) -> bool {
        self.on
    }

    pub fn peds(&self) -> f32 {
        self.peds
    }

    pub fn cars(&self) -> f32 {
        self.cars
    }

    pub fn threads(&self) -> &[(i32, u32)] {
        &self.threads
    }

    pub fn last_scan(&self) -> u64 {
        self.last_scan
    }

    pub fn last_kill(&self) -> u64 {
        self.last_kill
    }

    pub fn load<H: Host>(&mut self, host: &mut H) {
        self.loaded = true;
        self.on = host.ini_string("freeroam", "0") == "1";
        if !self.on {
            host.log("freeroam: off (story mode): the story's scripts are left alone, a new game plays its prologue");
            return;
        }
        self.wanted = host.ini_string("freeroam_wanted", "0") == "1";
        let peds = floats(&host.ini_string("freeroam_peds", ""));
        let cars = floats(&host.ini_string("freeroam_cars", ""));
        if !peds.is_empty() {
            self.peds = peds[0];
        }
        if !cars.is_empty() {
            self.cars = cars[0];
        }
        self.kill = vec![K_PROLOGUE, K_STORY_PAST_PROLOGUE];
        let kill = host.ini_string("freeroam_kill", "");
        let mut p = 0usize;
        let bytes = kill.as_bytes();
        while p < bytes.len() {
            let Some((h, used)) = hex_prefix(&kill[p..]) else {
                break;
            };
            let h = h as u32;
            if !self.kill.contains(&h) {
                self.kill.push(h);
            }
            p += used;
            while p < bytes.len() && (bytes[p] == b',' || bytes[p] == b' ') {
                p += 1;
            }
        }
        self.kill_ms = atoi_prefix(&host.ini_string("freeroam_kill_ms", "0")).clamp(0, 5000);
        let sp = floats(&host.ini_string("freeroam_spawn", ""));
        if sp.len() >= 3 {
            self.have_local_spawn = true;
            for k in 0..4 {
                self.spawn[k] = if k < sp.len() { sp[k] } else { 0.0 };
            }
        }
        host.log(&format!(
            "freeroam: on (police {}, peds {:.2}, cars {:.2}, {} scripts to end, looked for every {} ms, spawn {})",
            if self.wanted { "on" } else { "off" },
            f64::from(self.peds),
            f64::from(self.cars),
            self.kill.len(),
            self.kill_ms,
            if self.have_local_spawn {
                "from vimp.ini"
            } else {
                "from the server"
            }
        ));
    }

    pub fn on_info<H: Host>(&mut self, host: &mut H, data: &[u8]) {
        if data.len() < 3 {
            return;
        }
        let mut r = Reader::new(&data[3..]);
        let _ = r.u64();
        let _ = r.u16();
        let len = r.u8();
        if !r.ok || r.remaining() < usize::from(len) {
            return;
        }
        let name = String::from_utf8_lossy(&r.data[r.pos..r.pos + usize::from(len)]).into_owned();
        r.pos += usize::from(len);
        let players = r.u8();
        let max = r.u8();
        let has = r.u8() != 0;
        let mut s = [0f32; 4];
        if has {
            for v in &mut s {
                *v = r.f32();
            }
        }
        if !r.ok || self.answered {
            return;
        }
        self.answered = true;
        host.log(&format!(
            "freeroam: server \"{}\" ({}/{} players){}",
            name,
            players,
            max,
            if has { "" } else { ", no spawn point" }
        ));
        if has && !self.have_local_spawn {
            self.server_spawn = true;
            self.spawn = s;
            host.log(&format!(
                "freeroam: spawn {:.1} {:.1} {:.1}, heading {:.0}",
                f64::from(s[0]),
                f64::from(s[1]),
                f64::from(s[2]),
                f64::from(s[3])
            ));
        }
    }

    fn quiet(list: &[(i32, u32)], kill: &[u32]) -> Vec<(i32, u32)> {
        list.iter()
            .copied()
            .filter(|t| !kill.contains(&t.1))
            .collect()
    }

    fn scan_scripts<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        let mut now_list: Vec<(i32, u32)> = Vec::new();
        host.set_step("freeroam: script iterator");
        host.thread_iterator_reset();
        for _guard in 0..512 {
            let id = host.thread_iterator_next();
            if id == 0 {
                break;
            }
            host.set_step("freeroam: hash of thread");
            now_list.push((id, host.thread_hash(id)));
            host.set_step("freeroam: script iterator");
        }
        if !self.story_at.is_empty() && !self.threads.is_empty() {
            host.set_step("freeroam: our coords");
            let at = host.entity_coords(me);
            let close = self
                .story_at
                .iter()
                .any(|b| (b[0] - at[0]).hypot(b[1] - at[1]) < K_MISSION_RANGE);
            if close {
                for &(_, hash) in &now_list {
                    if hash == K_MISSIONS_SCRIPT || hash == K_OURS_SCRIPT {
                        continue;
                    }
                    if self.kill.contains(&hash) {
                        continue;
                    }
                    if self.threads.iter().any(|o| o.1 == hash) {
                        continue;
                    }
                    self.kill.push(hash);
                    self.missions += 1;
                    host.log(&format!(
                        "freeroam: script {:08X} started next to a mission's blip: ending it from now on ({} so far)",
                        hash, self.missions
                    ));
                }
            }
        }
        let pass =
            self.kill_ms <= 0 || now.wrapping_sub(self.last_kill_pass) >= self.kill_ms as u64;
        if pass {
            self.last_kill_pass = now;
        }
        let mut intruder = false;
        let mut ended: Vec<i32> = Vec::new();
        for &(id, h) in &now_list {
            if !self.kill.contains(&h) {
                continue;
            }
            intruder = true;
            if self.intruder_since == 0 {
                self.intruder_since = now;
                self.last_intruder_start = now;
            }
            if !pass {
                continue;
            }
            if h == K_PROLOGUE && self.ended_ids.contains(&id) {
                let seen = self.prologue_kept;
                self.prologue_kept += 1;
                if seen == 0 {
                    host.log(&format!(
                        "freeroam: the prologue (thread {}) is still running after it was ended: this game does not let it go",
                        id
                    ));
                }
            }
            host.set_step("freeroam: end script");
            host.terminate_thread(id);
            ended.push(id);
            if h == K_PROLOGUE {
                if self.prologue_first == 0 {
                    self.prologue_first = now;
                }
                self.prologue_ended += 1;
            }
            self.last_kill = now;
            self.last_intruder_ran = now.wrapping_sub(self.intruder_since);
            if self.killed % 100 == 0 {
                host.log(&format!(
                    "freeroam: ended script {:08X} (thread {}), {} times so far",
                    h,
                    id,
                    self.killed + 1
                ));
            }
            self.killed += 1;
        }
        if pass {
            self.ended_ids = ended;
        }
        if !intruder || pass {
            self.intruder_since = 0;
        }
        if Self::quiet(&now_list, &self.kill) != Self::quiet(&self.threads, &self.kill) {
            let mut added = String::new();
            let mut gone = String::new();
            for &(id, h) in &now_list {
                if !self.threads.contains(&(id, h)) {
                    added.push_str(&format!(" {:08X}:{}", h, id));
                }
            }
            for &(id, h) in &self.threads {
                if !now_list.contains(&(id, h)) {
                    gone.push_str(&format!(" {:08X}:{}", h, id));
                }
            }
            let gone_part = if gone.is_empty() {
                String::new()
            } else {
                format!("; gone:{}", gone)
            };
            host.log(&format!(
                "freeroam: {} scripts; new:{}{}",
                now_list.len(),
                if added.is_empty() { " -" } else { &added },
                gone_part
            ));
            self.threads = now_list;
        }
        self.last_scan = now;
    }

    fn place<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        let at = host.entity_coords(me);
        let dx = at[0] - self.spawn[0];
        let dy = at[1] - self.spawn[1];
        if dx * dx + dy * dy < 3.0 * 3.0 {
            self.placed = true;
            host.log(&format!(
                "freeroam: at the spawn point (try {})",
                self.tries
            ));
            return;
        }
        if now.wrapping_sub(self.last_try) < 1500 {
            return;
        }
        if self.tries >= 8 {
            self.placed = true;
            self.spawn_failed = true;
            host.log(&format!(
                "freeroam: could not move to the spawn point (still {:.0} m away)",
                f64::from((dx * dx + dy * dy).sqrt())
            ));
            return;
        }
        self.last_try = now;
        let to = [self.spawn[0], self.spawn[1], self.spawn[2]];
        if self.tries % 2 == 0 {
            host.set_entity_coords_no_offset(me, to);
            host.set_entity_heading(me, self.spawn[3]);
        } else {
            let player = host.player_index();
            host.start_player_teleport(player, to, self.spawn[3]);
        }
        self.tries += 1;
    }

    fn places_known<H: Host>(host: &mut H) -> bool {
        let base = host.game_base();
        let mut size_site = [0u8; 6];
        if !host.read_bytes(base.wrapping_add(K_PLACES_SIZE_SITE), &mut size_site) {
            return false;
        }
        let mut groups_site = [0u8; 7];
        if !host.read_bytes(
            base.wrapping_add(K_PLACES_GROUPS_SITE),
            &mut groups_site,
        ) {
            return false;
        }
        size_site == K_PLACES_SIZE_SITE_BYTES && groups_site == K_PLACES_GROUPS_SITE_BYTES
    }

    fn missions_off<H: Host>(host: &mut H) -> i32 {
        let base = host.game_base();
        let Some(size) = host.read_u32(base.wrapping_add(K_PLACES_SIZE)) else {
            return -1;
        };
        let Some(groups) = host.read_u64(base.wrapping_add(K_PLACES_GROUPS)) else {
            return -1;
        };
        if size == 0 || groups == 0 {
            return 0;
        }
        if size > 65536 || (size & (size - 1)) != 0 {
            return -1;
        }
        let mut off = 0i32;
        for i in 0..size {
            let group = groups.wrapping_add(u64::from(i) * u64::from(K_PLACE_GROUP_SIZE));
            for k in 0..16u32 {
                let Some(control) = host.read_u8(group.wrapping_add(u64::from(k))) else {
                    return -1;
                };
                if control & 0x80 != 0 {
                    continue;
                }
                let place = group
                    .wrapping_add(16)
                    .wrapping_add(u64::from(k) * u64::from(K_PLACE_SIZE));
                let flags = place.wrapping_add(u64::from(K_PLACE_FLAGS));
                let Some(value) = host.read_u32(flags) else {
                    return -1;
                };
                if value & 1 == 0 {
                    continue;
                }
                let Some(mut category) =
                    host.read_u64(place.wrapping_add(u64::from(K_PLACE_CATEGORY)))
                else {
                    return -1;
                };
                for _depth in 0..12 {
                    if category == 0 {
                        break;
                    }
                    let Some(name) = host.read_u32(category) else {
                        return -1;
                    };
                    if name == K_CATEGORY_MISSIONS || name == K_CATEGORY_SIDE_JOBS {
                        if host.interlocked_and(flags, !1u32).is_none() {
                            return -1;
                        }
                        off += 1;
                        break;
                    }
                    let Some(parent) = host.read_u64(category.wrapping_add(u64::from(K_CATEGORY_PARENT)))
                    else {
                        return -1;
                    };
                    category = parent;
                }
            }
        }
        off
    }

    fn hide_missions<H: Host>(&mut self, host: &mut H) {
        if self.mission_fault {
            return;
        }
        let first = self.mission_pass == 0;
        self.mission_pass += 1;
        if first && !Self::places_known(host) {
            self.mission_fault = true;
            host.log("freeroam: missions: this build of the game keeps them elsewhere: they stay in the pause map's lists");
            return;
        }
        let off = Self::missions_off(host);
        if off < 0 {
            self.mission_fault = true;
            host.log("freeroam: missions: the game's table could not be read: they stay in the pause map's lists from now on");
        } else if off != 0 {
            self.mission_off += off;
            host.log(&format!(
                "freeroam: missions: {} of the story's and side jobs off the map and its lists ({} so far)",
                off, self.mission_off
            ));
        }
    }

    fn blip_pool_known<H: Host>(host: &mut H) -> bool {
        let base = host.game_base();
        let mut site = [0u8; 7];
        if !host.read_bytes(base.wrapping_add(K_BLIP_POOL_SITE), &mut site) {
            return false;
        }
        site == K_BLIP_POOL_SITE_BYTES
    }

    fn add_story_at(&mut self, at: [f32; 3]) {
        for b in &self.story_at {
            if (b[0] - at[0]).hypot(b[1] - at[1]) < 1.0 {
                return;
            }
        }
        if self.story_at.len() < 64 {
            self.story_at.push(at);
        }
    }

    fn story_blips_raw<H: Host>(&mut self, host: &mut H) -> i32 {
        let base = host.game_base();
        let Some(pool) = host.read_u64(base.wrapping_add(K_BLIP_POOL)) else {
            return -1;
        };
        if pool == 0 {
            return 0;
        }
        let Some(storage) = host.read_u64(pool) else {
            return -1;
        };
        let Some(size) = host.read_u32(pool.wrapping_add(8)) else {
            return -1;
        };
        let Some(capacity) = host.read_u32(pool.wrapping_add(12)) else {
            return -1;
        };
        if storage == 0 || size != K_BLIP_SIZE || capacity == 0 || capacity > 65536 {
            return -1;
        }
        let Some(span) = host.committed_span(storage) else {
            return -1;
        };
        let committed = span / u64::from(K_BLIP_SIZE);
        let mut capacity = capacity;
        if committed < u64::from(capacity) {
            capacity = committed as u32;
        }
        let mut hidden = 0i32;
        for i in 0..capacity {
            let b = storage.wrapping_add(u64::from(i) * u64::from(K_BLIP_SIZE));
            let Some(id) = host.read_u32(b.wrapping_add(u64::from(K_BLIP_ID))) else {
                return -1;
            };
            if id == 0 || (id >> 8) != i {
                continue;
            }
            let Some(removing) = host.read_u8(b.wrapping_add(u64::from(K_BLIP_REMOVING))) else {
                return -1;
            };
            if removing != 0 {
                continue;
            }
            let Some(kind) = host.read_u32(b.wrapping_add(u64::from(K_BLIP_TYPE))) else {
                return -1;
            };
            let Some(styles) = host.read_u32(b.wrapping_add(u64::from(K_BLIP_STYLE_COUNT))) else {
                return -1;
            };
            let Some(style) = host.read_u64(b.wrapping_add(u64::from(K_BLIP_STYLES))) else {
                return -1;
            };
            let story = kind == K_STYLE_MISSION || kind == K_STYLE_TIMED;
            let mut marked = false;
            let mut already = false;
            if style != 0 {
                let limit = styles.min(16);
                for k in 0..limit {
                    let Some(modifier) = host.read_u32(style.wrapping_add(u64::from(k) * 4)) else {
                        return -1;
                    };
                    marked = marked || modifier == K_MODIFIER_MISSION;
                    already = already || modifier == K_MODIFIER_HIDDEN;
                }
            }
            if kind == K_STYLE_MISSION {
                let at = host.blip_coords(id as i32);
                self.add_story_at(at);
            }
            if (story || marked)
                && !already
                && host.blip_add_modifier(id as i32, K_MODIFIER_HIDDEN)
            {
                hidden += 1;
            }
        }
        hidden
    }

    fn hide_story_blips<H: Host>(&mut self, host: &mut H) {
        if self.blip_fault {
            return;
        }
        let first = self.blip_pass == 0;
        self.blip_pass += 1;
        if first && !Self::blip_pool_known(host) {
            self.blip_fault = true;
            host.log("freeroam: map icons: this build of the game keeps its blips elsewhere: the story's are left on the map");
            return;
        }
        let hidden = self.story_blips_raw(host);
        if hidden < 0 {
            self.blip_fault = true;
            host.log("freeroam: map icons: the blip pool could not be read: the story's are left on the map from now on");
            return;
        }
        if hidden > 0 {
            self.blip_hidden += hidden;
            host.log(&format!(
                "freeroam: map icons: {} of the story's hidden ({} so far)",
                hidden, self.blip_hidden
            ));
        }
    }

    fn report<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if self.reported || now.wrapping_sub(self.up_at) < 30000 {
            return;
        }
        self.reported = true;
        let prologue = if self.prologue_ended == 0 {
            "never seen (this game did not start it: a save past it, or a game whose prologue is another script)".to_string()
        } else {
            format!(
                "ended {} times, first {} ms after the world was up{}",
                self.prologue_ended,
                self.prologue_first.wrapping_sub(self.up_at),
                if self.prologue_kept != 0 {
                    ", BUT it kept running after it was ended"
                } else {
                    ", it stays ended"
                }
            )
        };
        let spawn = if self.placed {
            if self.spawn_failed {
                "could not move there"
            } else {
                "at the server's spawn point"
            }
        } else if self.have_local_spawn || self.server_spawn {
            "still moving there"
        } else if self.answered {
            "the server has none (the player stays where the game put them)"
        } else {
            "the server did not answer"
        };
        let at = host.entity_coords(me);
        host.log(&format!(
            "freeroam: start report: prologue ({:08X}) {}; spawn: {}; at {:.0} {:.0} {:.0}; {} scripts running, {} ended in all",
            K_PROLOGUE,
            prologue,
            spawn,
            f64::from(at[0]),
            f64::from(at[1]),
            f64::from(at[2]),
            self.threads.len(),
            self.killed
        ));
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if !self.loaded {
            self.load(host);
        }
        if !self.on {
            return;
        }
        if !self.answered && self.asks < 10 && now.wrapping_sub(self.last_ask) >= 2000 {
            host.send_info(now);
            self.last_ask = now;
            self.asks += 1;
        }
        if self.peds >= 0.0 {
            host.set_ped_density(self.peds);
            host.set_scenario_ped_density(self.peds);
        }
        if self.cars >= 0.0 {
            host.set_vehicle_density(self.cars);
            host.set_random_vehicle_density(self.cars);
            host.set_parked_vehicle_density(self.cars);
        }
        let loading = host.loading_screen_active();
        let faded_in = host.screen_faded_in();
        let up = host.ped_valid(me) && !loading && faded_in;
        if host.ped_valid(me) && self.ped_since == 0 {
            self.ped_since = now;
        }
        if !up {
            self.ready_since = 0;
            if self.ped_since != 0
                && self.up_at == 0
                && !self.not_up_said
                && now.wrapping_sub(self.ped_since) >= 60000
            {
                self.not_up_said = true;
                host.log(&format!(
                    "freeroam: the world is not up 60 s after our ped exists (loading screen {}, screen faded in {}): the story's scripts are not ended until it is",
                    if loading { "on" } else { "off" },
                    if faded_in { "yes" } else { "no" }
                ));
            }
            return;
        }
        if self.ready_since == 0 {
            self.ready_since = now;
        }
        if now.wrapping_sub(self.ready_since) < 3000 {
            return;
        }
        if self.up_at == 0 {
            self.up_at = now;
            if self.not_up_said {
                host.log(&format!(
                    "freeroam: the world is up {} s after our ped existed",
                    now.wrapping_sub(self.ped_since) / 1000
                ));
            }
        }
        self.scan_scripts(host, me, now);
        if !self.wanted && now.wrapping_sub(self.last_wanted) >= 1000 {
            self.last_wanted = now;
            host.set_max_wanted_level(0);
            host.clear_player_wanted_level(me);
        }
        let triggered = self.story_handoff.after_scan(self.killed, || {
            host.render_script_cams(false);
            host.clear_ped_tasks_immediately(me);
            host.freeze_entity_position(me, false);
            host.log("freeroam: script cameras off, player tasks cleared");
        });
        if triggered {
            self.placed = false;
            self.spawn_failed = false;
            self.tries = 0;
        }
        if !self.placed && (self.have_local_spawn || self.server_spawn) {
            self.place(host, me, now);
        }
        if now >= self.blip_next {
            self.blip_next = now.wrapping_add(2000);
            self.hide_story_blips(host);
            self.hide_missions(host);
        }
        self.report(host, me, now);
    }

    pub fn intruder_text(&self, now: u64) -> String {
        if !self.on || self.kill.is_empty() {
            return "none to end".to_string();
        }
        if self.last_intruder_start == 0 {
            return "none seen yet".to_string();
        }
        format!(
            "last started {} ms ago, ran {} ms{}; looked for every {} ms",
            now.wrapping_sub(self.last_intruder_start),
            self.last_intruder_ran,
            if self.intruder_since != 0 {
                " (one is running now)"
            } else {
                ""
            },
            self.kill_ms
        )
    }

    pub fn set_kill_ms(&mut self, ms: i32) {
        self.kill_ms = ms;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const BASE: u64 = 0x1000_0000;
    const ME: u64 = 0xABCD;

    struct Mock {
        ini: BTreeMap<String, String>,
        ini_reads: Vec<(String, String)>,
        logs: Vec<String>,
        steps: Vec<String>,
        calls: Vec<String>,
        sent_info: Vec<u64>,
        loading: bool,
        faded_in: bool,
        ped_valid: bool,
        threads: Vec<(i32, u32)>,
        thread_pos: usize,
        thread_next_calls: usize,
        thread_hash_calls: usize,
        coords: [f32; 3],
        terminated: Vec<i32>,
        render_cams: Vec<bool>,
        cleared_tasks: Vec<u64>,
        frozen: Vec<(u64, bool)>,
        set_coords: Vec<(u64, [f32; 3])>,
        headings: Vec<(u64, f32)>,
        player_index: i32,
        teleports: Vec<(i32, [f32; 3], f32)>,
        wanted_max: Vec<i32>,
        wanted_cleared: Vec<u64>,
        mem: BTreeMap<u64, u8>,
        faults: Vec<(u64, u64)>,
        reads: usize,
        committed: BTreeMap<u64, u64>,
        blip_positions: BTreeMap<i32, [f32; 3]>,
        blip_modifiers: Vec<(i32, u32)>,
        blip_add_ok: bool,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                ini: BTreeMap::new(),
                ini_reads: Vec::new(),
                logs: Vec::new(),
                steps: Vec::new(),
                calls: Vec::new(),
                sent_info: Vec::new(),
                loading: false,
                faded_in: true,
                ped_valid: true,
                threads: Vec::new(),
                thread_pos: 0,
                thread_next_calls: 0,
                thread_hash_calls: 0,
                coords: [0.0, 0.0, 0.0],
                terminated: Vec::new(),
                render_cams: Vec::new(),
                cleared_tasks: Vec::new(),
                frozen: Vec::new(),
                set_coords: Vec::new(),
                headings: Vec::new(),
                player_index: 7,
                teleports: Vec::new(),
                wanted_max: Vec::new(),
                wanted_cleared: Vec::new(),
                mem: BTreeMap::new(),
                faults: Vec::new(),
                reads: 0,
                committed: BTreeMap::new(),
                blip_positions: BTreeMap::new(),
                blip_modifiers: Vec::new(),
                blip_add_ok: true,
            }
        }

        fn read_raw(&self, addr: u64, len: u64) -> Option<Vec<u8>> {
            if self
                .faults
                .iter()
                .any(|&(f, fl)| addr < f.saturating_add(fl) && f < addr.saturating_add(len))
            {
                return None;
            }
            let mut out = Vec::with_capacity(len as usize);
            for i in 0..len {
                out.push(*self.mem.get(&addr.wrapping_add(i))?);
            }
            Some(out)
        }

        fn put_bytes(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr + i as u64, *b);
            }
        }

        fn put_u8(&mut self, addr: u64, v: u8) {
            self.mem.insert(addr, v);
        }

        fn put_u32(&mut self, addr: u64, v: u32) {
            self.put_bytes(addr, &v.to_le_bytes());
        }

        fn put_u64(&mut self, addr: u64, v: u64) {
            self.put_bytes(addr, &v.to_le_bytes());
        }

        fn u32_at(&self, addr: u64) -> Option<u32> {
            let b = self.read_raw(addr, 4)?;
            Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        }

        fn fault(&mut self, addr: u64, len: u64) {
            self.faults.push((addr, len));
        }
    }

    impl Host for Mock {
        fn ini_string(&mut self, key: &str, default: &str) -> String {
            self.ini_reads.push((key.to_string(), default.to_string()));
            self.ini
                .get(key)
                .cloned()
                .unwrap_or_else(|| default.to_string())
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn set_step(&mut self, step: &str) {
            self.steps.push(step.to_string());
        }

        fn send_info(&mut self, now: u64) {
            self.sent_info.push(now);
            self.calls.push(format!("send_info {}", now));
        }

        fn set_ped_density(&mut self, value: f32) {
            self.calls.push(format!("ped_density {:.2}", value));
        }

        fn set_scenario_ped_density(&mut self, value: f32) {
            self.calls.push(format!("scenario_ped_density {:.2}", value));
        }

        fn set_vehicle_density(&mut self, value: f32) {
            self.calls.push(format!("vehicle_density {:.2}", value));
        }

        fn set_random_vehicle_density(&mut self, value: f32) {
            self.calls.push(format!("random_vehicle_density {:.2}", value));
        }

        fn set_parked_vehicle_density(&mut self, value: f32) {
            self.calls.push(format!("parked_vehicle_density {:.2}", value));
        }

        fn loading_screen_active(&mut self) -> bool {
            self.loading
        }

        fn screen_faded_in(&mut self) -> bool {
            self.faded_in
        }

        fn ped_valid(&mut self, _me: u64) -> bool {
            self.ped_valid
        }

        fn thread_iterator_reset(&mut self) {
            self.thread_pos = 0;
        }

        fn thread_iterator_next(&mut self) -> i32 {
            self.thread_next_calls += 1;
            if self.thread_pos < self.threads.len() {
                let id = self.threads[self.thread_pos].0;
                self.thread_pos += 1;
                id
            } else {
                0
            }
        }

        fn thread_hash(&mut self, id: i32) -> u32 {
            self.thread_hash_calls += 1;
            self.threads
                .iter()
                .find(|t| t.0 == id)
                .map(|t| t.1)
                .unwrap_or(0)
        }

        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.calls.push(format!("coords {:X}", entity));
            self.coords
        }

        fn terminate_thread(&mut self, id: i32) {
            self.terminated.push(id);
            self.calls.push(format!("terminate {}", id));
        }

        fn set_max_wanted_level(&mut self, level: i32) {
            self.wanted_max.push(level);
            self.calls.push(format!("max_wanted {}", level));
        }

        fn clear_player_wanted_level(&mut self, me: u64) {
            self.wanted_cleared.push(me);
            self.calls.push(format!("clear_wanted {:X}", me));
        }

        fn render_script_cams(&mut self, on: bool) {
            self.render_cams.push(on);
            self.calls.push(format!("render_cams {}", on));
        }

        fn clear_ped_tasks_immediately(&mut self, me: u64) {
            self.cleared_tasks.push(me);
            self.calls.push(format!("clear_tasks {:X}", me));
        }

        fn freeze_entity_position(&mut self, me: u64, freeze: bool) {
            self.frozen.push((me, freeze));
            self.calls.push(format!("freeze {:X} {}", me, freeze));
        }

        fn set_entity_coords_no_offset(&mut self, me: u64, at: [f32; 3]) {
            self.set_coords.push((me, at));
            self.calls.push(format!(
                "set_coords {:X} {:.1} {:.1} {:.1}",
                me, at[0], at[1], at[2]
            ));
        }

        fn set_entity_heading(&mut self, me: u64, heading: f32) {
            self.headings.push((me, heading));
            self.calls.push(format!("heading {:X} {:.1}", me, heading));
        }

        fn player_index(&mut self) -> i32 {
            self.calls.push("player_index".to_string());
            self.player_index
        }

        fn start_player_teleport(&mut self, player: i32, at: [f32; 3], heading: f32) {
            self.teleports.push((player, at, heading));
            self.calls.push(format!(
                "teleport {} {:.1} {:.1} {:.1} {:.1}",
                player, at[0], at[1], at[2], heading
            ));
        }

        fn game_base(&mut self) -> u64 {
            BASE
        }

        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            self.reads += 1;
            let Some(raw) = self.read_raw(addr, out.len() as u64) else {
                return false;
            };
            out.copy_from_slice(&raw);
            true
        }

        fn read_u8(&mut self, addr: u64) -> Option<u8> {
            self.reads += 1;
            self.read_raw(addr, 1).map(|b| b[0])
        }

        fn read_u32(&mut self, addr: u64) -> Option<u32> {
            self.reads += 1;
            let b = self.read_raw(addr, 4)?;
            Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        }

        fn read_u64(&mut self, addr: u64) -> Option<u64> {
            self.reads += 1;
            let b = self.read_raw(addr, 8)?;
            Some(u64::from_le_bytes([
                b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
            ]))
        }

        fn interlocked_and(&mut self, addr: u64, mask: u32) -> Option<u32> {
            self.reads += 1;
            let b = self.read_raw(addr, 4)?;
            let old = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            let new = old & mask;
            self.calls
                .push(format!("interlocked_and {:X} {:X}", addr, mask));
            self.put_u32(addr, new);
            Some(old)
        }

        fn committed_span(&mut self, addr: u64) -> Option<u64> {
            self.reads += 1;
            self.committed.get(&addr).copied()
        }

        fn blip_coords(&mut self, id: i32) -> [f32; 3] {
            self.calls.push(format!("blip_coords {}", id));
            self.blip_positions
                .get(&id)
                .copied()
                .unwrap_or([0.0, 0.0, 0.0])
        }

        fn blip_add_modifier(&mut self, id: i32, modifier: u32) -> bool {
            self.blip_modifiers.push((id, modifier));
            self.calls
                .push(format!("blip_add_modifier {} {:X}", id, modifier));
            self.blip_add_ok
        }
    }

    fn info_reply(name: &str, players: u8, max: u8, spawn: Option<[f32; 4]>) -> Vec<u8> {
        let mut out = vec![0x56, 0x00, 13];
        out.extend_from_slice(&1234u64.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.push(name.len() as u8);
        out.extend_from_slice(name.as_bytes());
        out.push(players);
        out.push(max);
        match spawn {
            Some(s) => {
                out.push(1);
                for v in s {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            None => out.push(0),
        }
        out
    }

    fn on_state(cfg: &[(&str, &str)]) -> (Freeroam, Mock) {
        let mut m = Mock::new();
        m.ini.insert("freeroam".to_string(), "1".to_string());
        for (k, v) in cfg {
            m.ini.insert((*k).to_string(), (*v).to_string());
        }
        let mut c = Freeroam::new();
        c.load(&mut m);
        m.logs.clear();
        m.steps.clear();
        m.calls.clear();
        (c, m)
    }

    #[test]
    fn constants_match_cpp() {
        assert_eq!(K_PROLOGUE, 0xF024_C932);
        assert_eq!(K_STORY_PAST_PROLOGUE, 0x02FF_4AE9);
        assert_eq!(K_MISSIONS_SCRIPT, 0x71BD_9CF7);
        assert_eq!(K_OURS_SCRIPT, 0x5B5E_EFFE);
        assert_eq!(K_MISSION_RANGE, 120.0);
        assert_eq!(K_BLIP_POOL_SITE, 0x00C1_C166);
        assert_eq!(K_BLIP_POOL, 0x07BC_6828);
        assert_eq!(
            K_BLIP_POOL_SITE_BYTES,
            [0x48, 0x8B, 0x0D, 0xBB, 0xA6, 0xFA, 0x06]
        );
        assert_eq!(K_BLIP_SIZE, 336);
        assert_eq!(K_BLIP_TYPE, 136);
        assert_eq!(K_BLIP_STYLE_COUNT, 68);
        assert_eq!(K_BLIP_STYLES, 72);
        assert_eq!(K_BLIP_ID, 320);
        assert_eq!(K_BLIP_REMOVING, 330);
        assert_eq!(K_STYLE_MISSION, 0x63B8_3205);
        assert_eq!(K_STYLE_TIMED, 0x50A1_2A3A);
        assert_eq!(K_MODIFIER_MISSION, 0x847B_687A);
        assert_eq!(K_MODIFIER_HIDDEN, 0xB946_AEF0);
        assert_eq!(K_PLACES_SIZE, 0x09E2_5070);
        assert_eq!(K_PLACES_GROUPS, 0x09E2_5078);
        assert_eq!(K_PLACES_SIZE_SITE, 0x02F0_4FE9);
        assert_eq!(K_PLACES_GROUPS_SITE, 0x02F0_4FF6);
        assert_eq!(K_PLACES_SIZE_SITE_BYTES, [0x8B, 0x15, 0x81, 0x00, 0xF2, 0x06]);
        assert_eq!(
            K_PLACES_GROUPS_SITE_BYTES,
            [0x48, 0x8B, 0x05, 0x7B, 0x00, 0xF2, 0x06]
        );
        assert_eq!(K_PLACE_GROUP_SIZE, 0xD10);
        assert_eq!(K_PLACE_SIZE, 0xD0);
        assert_eq!(K_PLACE_CATEGORY, 0x10);
        assert_eq!(K_PLACE_FLAGS, 0x18);
        assert_eq!(K_CATEGORY_PARENT, 8);
        assert_eq!(K_CATEGORY_MISSIONS, 0xBD25_5B9F);
        assert_eq!(K_CATEGORY_SIDE_JOBS, 0x86E9_2294);
    }

    #[test]
    fn load_reports_off_and_parses_configuration() {
        let mut m = Mock::new();
        m.ini.insert("freeroam".to_string(), "0".to_string());
        let mut c = Freeroam::new();
        c.step(&mut m, ME, 10);
        assert!(c.loaded);
        assert!(!c.on());
        assert_eq!(
            m.logs,
            vec!["freeroam: off (story mode): the story's scripts are left alone, a new game plays its prologue".to_string()]
        );
        assert_eq!(
            m.ini_reads,
            vec![("freeroam".to_string(), "0".to_string())]
        );
        c.step(&mut m, ME, 5000);
        assert_eq!(m.ini_reads.len(), 1);
        assert!(m.calls.is_empty());
        assert!(m.sent_info.is_empty());

        let mut m = Mock::new();
        m.ini.insert("freeroam".to_string(), "1".to_string());
        let mut c = Freeroam::new();
        c.load(&mut m);
        assert_eq!(
            m.logs,
            vec!["freeroam: on (police off, peds -1.00, cars -1.00, 2 scripts to end, looked for every 0 ms, spawn from the server)".to_string()]
        );
        assert_eq!(
            m.ini_reads,
            vec![
                ("freeroam".to_string(), "0".to_string()),
                ("freeroam_wanted".to_string(), "0".to_string()),
                ("freeroam_peds".to_string(), String::new()),
                ("freeroam_cars".to_string(), String::new()),
                ("freeroam_kill".to_string(), String::new()),
                ("freeroam_kill_ms".to_string(), "0".to_string()),
                ("freeroam_spawn".to_string(), String::new()),
            ]
        );
        assert_eq!(c.kill, vec![K_PROLOGUE, K_STORY_PAST_PROLOGUE]);
        assert!(!c.have_local_spawn);
        assert_eq!(c.spawn, [0.0, 0.0, 0.0, 0.0]);
        assert_eq!(c.kill_ms, 0);
        assert_eq!(c.peds(), -1.0);
        assert_eq!(c.cars(), -1.0);

        let mut m = Mock::new();
        m.ini.insert("freeroam".to_string(), "1".to_string());
        for (k, v) in [
            ("freeroam_wanted", "1"),
            ("freeroam_peds", "0.5, 0.25"),
            ("freeroam_cars", "1e-1"),
            ("freeroam_kill", "F024C932,0xABCDEF, abcdef , 123,xyz,456"),
            ("freeroam_kill_ms", "9999"),
            ("freeroam_spawn", "1.5,2.5,3.5,90,extra"),
        ] {
            m.ini.insert(k.to_string(), v.to_string());
        }
        let mut c = Freeroam::new();
        c.load(&mut m);
        assert!(c.on());
        assert!(c.wanted);
        assert_eq!(c.peds(), 0.5);
        assert_eq!(c.cars(), 0.1);
        assert_eq!(
            c.kill,
            vec![K_PROLOGUE, K_STORY_PAST_PROLOGUE, 0xABCDEF, 0x123]
        );
        assert_eq!(c.kill_ms, 5000);
        assert!(c.have_local_spawn);
        assert_eq!(c.spawn, [1.5, 2.5, 3.5, 90.0]);
        assert_eq!(
            m.logs,
            vec!["freeroam: on (police on, peds 0.50, cars 0.10, 4 scripts to end, looked for every 5000 ms, spawn from vimp.ini)".to_string()]
        );

        let (c, _) = on_state(&[
            ("freeroam_kill_ms", "-5"),
            ("freeroam_spawn", "1,2"),
            ("freeroam_peds", ""),
            ("freeroam_cars", ".75"),
        ]);
        assert_eq!(c.kill_ms, 0);
        assert!(!c.have_local_spawn);
        assert_eq!(c.peds(), -1.0);
        assert_eq!(c.cars(), 0.75);

        let (c, _) = on_state(&[("freeroam_kill_ms", "abc")]);
        assert_eq!(c.kill_ms, 0);
        let (c, _) = on_state(&[("freeroam_kill", "zz")]);
        assert_eq!(c.kill, vec![K_PROLOGUE, K_STORY_PAST_PROLOGUE]);
    }

    #[test]
    fn on_info_parses_server_reply_once_and_respects_local_spawn() {
        let (mut c, mut m) = on_state(&[]);
        c.on_info(&mut m, &[1, 2]);
        c.on_info(&mut m, &[1, 2, 13]);
        c.on_info(&mut m, &[1, 2, 13, 0, 0]);
        assert!(m.logs.is_empty());
        assert!(!c.answered);

        let reply = info_reply("Server A", 3, 32, Some([10.0, 20.0, 30.0, 180.0]));
        c.on_info(&mut m, &reply);
        assert_eq!(
            m.logs,
            vec![
                "freeroam: server \"Server A\" (3/32 players)".to_string(),
                "freeroam: spawn 10.0 20.0 30.0, heading 180".to_string()
            ]
        );
        assert!(c.answered);
        assert!(c.server_spawn);
        assert_eq!(c.spawn, [10.0, 20.0, 30.0, 180.0]);
        let again = info_reply("Other", 1, 2, Some([1.0, 1.0, 1.0, 1.0]));
        c.on_info(&mut m, &again);
        assert_eq!(m.logs.len(), 2);
        assert_eq!(c.spawn, [10.0, 20.0, 30.0, 180.0]);

        let (mut c, mut m) = on_state(&[]);
        let no_spawn = info_reply("Empty", 0, 8, None);
        c.on_info(&mut m, &no_spawn);
        assert_eq!(
            m.logs,
            vec!["freeroam: server \"Empty\" (0/8 players), no spawn point".to_string()]
        );
        assert!(c.answered);
        assert!(!c.server_spawn);

        let (mut c, mut m) = on_state(&[("freeroam_spawn", "7,8,9,45")]);
        let reply = info_reply("Local", 2, 4, Some([10.0, 20.0, 30.0, 180.0]));
        c.on_info(&mut m, &reply);
        assert_eq!(
            m.logs,
            vec!["freeroam: server \"Local\" (2/4 players)".to_string()]
        );
        assert!(c.answered);
        assert!(!c.server_spawn);
        assert_eq!(c.spawn, [7.0, 8.0, 9.0, 45.0]);

        let (mut c, mut m) = on_state(&[]);
        let mut short = vec![0, 0, 13];
        short.extend_from_slice(&1u64.to_le_bytes());
        short.extend_from_slice(&1u16.to_le_bytes());
        short.push(4);
        short.extend_from_slice(b"abcd");
        short.push(1);
        short.push(2);
        short.push(1);
        short.extend_from_slice(&1.0f32.to_le_bytes());
        c.on_info(&mut m, &short);
        assert!(!c.answered);
        assert!(m.logs.is_empty());
        let mut bad_len = vec![0, 0, 13];
        bad_len.extend_from_slice(&1u64.to_le_bytes());
        bad_len.extend_from_slice(&1u16.to_le_bytes());
        bad_len.push(9);
        bad_len.extend_from_slice(b"ab");
        c.on_info(&mut m, &bad_len);
        assert!(!c.answered);
        assert!(m.logs.is_empty());
        let good = info_reply("Ok", 1, 1, None);
        c.on_info(&mut m, &good);
        assert!(c.answered);
        assert_eq!(m.logs.len(), 1);
    }

    #[test]
    fn step_asks_info_caps_and_applies_density() {
        let (mut c, mut m) = on_state(&[("freeroam_peds", "0.5"), ("freeroam_cars", "0.25")]);
        c.blip_fault = true;
        c.mission_fault = true;
        m.ped_valid = false;
        c.step(&mut m, ME, 0);
        assert!(m.sent_info.is_empty());
        assert_eq!(
            m.calls,
            vec![
                "ped_density 0.50",
                "scenario_ped_density 0.50",
                "vehicle_density 0.25",
                "random_vehicle_density 0.25",
                "parked_vehicle_density 0.25",
            ]
        );
        m.calls.clear();
        c.step(&mut m, ME, 1999);
        assert!(m.sent_info.is_empty());
        c.step(&mut m, ME, 2000);
        assert_eq!(m.sent_info, vec![2000]);
        assert_eq!(c.asks, 1);
        assert_eq!(c.last_ask, 2000);
        c.step(&mut m, ME, 3999);
        assert_eq!(m.sent_info.len(), 1);
        let mut now = 4000u64;
        for i in 2..=10u32 {
            c.step(&mut m, ME, now);
            assert_eq!(c.asks, i as i32);
            now += 2000;
        }
        assert_eq!(m.sent_info.len(), 10);
        c.step(&mut m, ME, 100_000);
        assert_eq!(m.sent_info.len(), 10);
        assert_eq!(c.asks, 10);
        c.answered = true;
        c.step(&mut m, ME, 200_000);
        assert_eq!(m.sent_info.len(), 10);

        let (mut c, mut m) = on_state(&[]);
        c.blip_fault = true;
        c.mission_fault = true;
        c.answered = true;
        c.step(&mut m, ME, 10);
        assert!(m.calls.is_empty());
    }

    #[test]
    fn world_up_gates_on_ped_loading_fade_and_logs_late_world() {
        let (mut c, mut m) = on_state(&[]);
        c.blip_fault = true;
        c.mission_fault = true;
        c.answered = true;
        m.ped_valid = false;
        c.step(&mut m, ME, 100);
        assert_eq!(c.ped_since, 0);
        assert_eq!(c.ready_since, 0);

        m.ped_valid = true;
        m.loading = true;
        m.faded_in = true;
        c.step(&mut m, ME, 1000);
        assert_eq!(c.ped_since, 1000);
        assert_eq!(c.ready_since, 0);
        assert!(m.logs.is_empty());

        c.step(&mut m, ME, 60_999);
        assert!(m.logs.is_empty());
        m.loading = true;
        m.faded_in = false;
        c.step(&mut m, ME, 61_000);
        assert_eq!(
            m.logs,
            vec!["freeroam: the world is not up 60 s after our ped exists (loading screen on, screen faded in no): the story's scripts are not ended until it is".to_string()]
        );
        assert!(c.not_up_said);

        m.loading = false;
        m.faded_in = true;
        c.step(&mut m, ME, 70_000);
        assert_eq!(c.ready_since, 70_000);
        assert_eq!(c.up_at, 0);
        c.step(&mut m, ME, 72_999);
        assert_eq!(c.up_at, 0);
        assert_eq!(m.logs.len(), 1);
        c.step(&mut m, ME, 73_000);
        assert_eq!(c.up_at, 73_000);
        assert_eq!(
            m.logs,
            vec![
                "freeroam: the world is not up 60 s after our ped exists (loading screen on, screen faded in no): the story's scripts are not ended until it is".to_string(),
                "freeroam: the world is up 72 s after our ped existed".to_string(),
            ]
        );
        assert_eq!(m.wanted_max, vec![0]);
        assert_eq!(m.wanted_cleared, vec![ME]);

        let (mut c, mut m) = on_state(&[]);
        c.blip_fault = true;
        c.mission_fault = true;
        c.answered = true;
        m.ped_valid = true;
        c.step(&mut m, ME, 100);
        c.step(&mut m, ME, 3100);
        assert_eq!(c.up_at, 3100);
        assert!(m.logs.is_empty());
    }

    #[test]
    fn scan_scripts_lists_changes_and_ends_killed_threads() {
        let (mut c, mut m) = on_state(&[]);
        m.threads = vec![(10, K_PROLOGUE), (11, 0x1111)];
        c.scan_scripts(&mut m, ME, 5000);
        assert_eq!(m.terminated, vec![10]);
        assert_eq!(c.killed, 1);
        assert_eq!(c.last_kill, 5000);
        assert_eq!(c.last_intruder_ran, 0);
        assert_eq!(c.intruder_since, 0);
        assert_eq!(c.prologue_ended, 1);
        assert_eq!(c.prologue_first, 5000);
        assert_eq!(c.ended_ids, vec![10]);
        assert_eq!(c.threads, vec![(10, K_PROLOGUE), (11, 0x1111)]);
        assert_eq!(c.last_scan(), 5000);
        assert_eq!(
            m.logs,
            vec![
                "freeroam: ended script F024C932 (thread 10), 1 times so far".to_string(),
                "freeroam: 2 scripts; new: F024C932:10 00001111:11".to_string(),
            ]
        );
        assert_eq!(
            m.steps,
            vec![
                "freeroam: script iterator",
                "freeroam: hash of thread",
                "freeroam: script iterator",
                "freeroam: hash of thread",
                "freeroam: script iterator",
                "freeroam: end script",
            ]
        );

        m.logs.clear();
        m.terminated.clear();
        c.scan_scripts(&mut m, ME, 6000);
        assert_eq!(m.terminated, vec![10]);
        assert_eq!(c.killed, 2);
        assert_eq!(c.prologue_ended, 2);
        assert_eq!(c.prologue_first, 5000);
        assert_eq!(c.prologue_kept, 1);
        assert_eq!(c.last_intruder_ran, 0);
        assert_eq!(c.last_intruder_start, 6000);
        assert_eq!(
            m.logs,
            vec!["freeroam: the prologue (thread 10) is still running after it was ended: this game does not let it go".to_string()]
        );

        m.threads = vec![(10, K_PROLOGUE), (12, 0x2222)];
        m.logs.clear();
        m.terminated.clear();
        c.scan_scripts(&mut m, ME, 7000);
        assert_eq!(m.terminated, vec![10]);
        assert_eq!(c.killed, 3);
        assert_eq!(c.prologue_kept, 2);
        assert_eq!(c.last_kill, 7000);
        assert_eq!(c.threads, vec![(10, K_PROLOGUE), (12, 0x2222)]);
        assert_eq!(c.last_scan(), 7000);
        assert_eq!(
            m.logs,
            vec!["freeroam: 2 scripts; new: 00002222:12; gone: 00001111:11".to_string()]
        );

        m.threads = vec![(10, K_PROLOGUE)];
        m.logs.clear();
        c.scan_scripts(&mut m, ME, 8000);
        assert_eq!(
            m.logs,
            vec!["freeroam: 1 scripts; new: -; gone: 00002222:12".to_string()]
        );
        assert_eq!(c.threads, vec![(10, K_PROLOGUE)]);
    }

    #[test]
    fn scan_scripts_caps_thread_iteration_at_512() {
        let (mut c, mut m) = on_state(&[]);
        m.threads = (0..520)
            .map(|i| (i + 1, 0x2000_0000 + i as u32))
            .collect();
        c.scan_scripts(&mut m, ME, 100);
        assert_eq!(m.thread_next_calls, 512);
        assert_eq!(m.thread_hash_calls, 512);
        assert_eq!(c.threads.len(), 512);
        assert_eq!(c.threads[0], (1, 0x2000_0000));
        assert_eq!(c.threads[511], (512, 0x2000_01FF));
        assert_eq!(m.logs.len(), 1);
        assert!(m.logs[0].starts_with("freeroam: 512 scripts; new: 20000000:1"));
    }

    #[test]
    fn scan_scripts_adds_scripts_starting_near_story_blips() {
        let (mut c, mut m) = on_state(&[]);
        c.threads = vec![(1, 0xAAAA)];
        c.story_at = vec![[100.0, 100.0, 0.0]];
        c.kill = vec![K_PROLOGUE, K_STORY_PAST_PROLOGUE];
        m.threads = vec![
            (2, K_MISSIONS_SCRIPT),
            (3, K_OURS_SCRIPT),
            (4, K_PROLOGUE),
            (5, 0xDDDD),
            (6, 0xAAAA),
            (7, 0xDDDD),
        ];
        m.coords = [219.0, 100.0, 0.0];
        c.scan_scripts(&mut m, ME, 100);
        assert_eq!(c.missions, 1);
        assert_eq!(c.kill, vec![K_PROLOGUE, K_STORY_PAST_PROLOGUE, 0xDDDD]);
        assert_eq!(m.terminated, vec![4, 5, 7]);
        assert_eq!(
            m.logs,
            vec![
                "freeroam: script 0000DDDD started next to a mission's blip: ending it from now on (1 so far)".to_string(),
                "freeroam: ended script F024C932 (thread 4), 1 times so far".to_string(),
                "freeroam: 6 scripts; new: 71BD9CF7:2 5B5EEFFE:3 F024C932:4 0000DDDD:5 0000AAAA:6 0000DDDD:7; gone: 0000AAAA:1".to_string(),
            ]
        );
        assert!(m.steps.contains(&"freeroam: our coords".to_string()));

        let (mut c, mut m) = on_state(&[]);
        c.threads = vec![(1, 0xAAAA)];
        c.story_at = vec![[100.0, 100.0, 0.0]];
        m.coords = [220.0, 100.0, 0.0];
        m.threads = vec![(2, 0xBBBB)];
        c.scan_scripts(&mut m, ME, 10);
        assert!(!c.kill.contains(&0xBBBB));
        assert!(m.steps.contains(&"freeroam: our coords".to_string()));

        let (mut c, mut m) = on_state(&[]);
        c.story_at = vec![[100.0, 100.0, 0.0]];
        m.coords = [100.0, 100.0, 0.0];
        m.threads = vec![(2, 0xBBBB)];
        c.scan_scripts(&mut m, ME, 10);
        assert!(!c.kill.contains(&0xBBBB));
        assert!(!m.steps.contains(&"freeroam: our coords".to_string()));
    }

    #[test]
    fn scan_scripts_kill_ms_gates_termination_and_tracks_intruder() {
        let (mut c, mut m) = on_state(&[("freeroam_kill_ms", "1000")]);
        m.threads = vec![(10, K_PROLOGUE)];
        c.scan_scripts(&mut m, ME, 5000);
        assert_eq!(m.terminated, vec![10]);
        assert_eq!(c.last_kill_pass, 5000);
        assert_eq!(c.intruder_since, 0);
        assert_eq!(
            c.intruder_text(5100),
            "last started 100 ms ago, ran 0 ms; looked for every 1000 ms"
        );

        m.terminated.clear();
        m.threads = vec![(10, K_PROLOGUE), (11, 0x7777)];
        c.scan_scripts(&mut m, ME, 5500);
        assert!(m.terminated.is_empty());
        assert_eq!(c.intruder_since, 5500);
        assert_eq!(c.last_intruder_start, 5500);
        assert_eq!(c.last_intruder_ran, 0);
        assert_eq!(
            c.intruder_text(5600),
            "last started 100 ms ago, ran 0 ms (one is running now); looked for every 1000 ms"
        );

        m.terminated.clear();
        m.threads = vec![(10, K_PROLOGUE)];
        c.scan_scripts(&mut m, ME, 6000);
        assert_eq!(m.terminated, vec![10]);
        assert_eq!(c.last_kill_pass, 6000);
        assert_eq!(c.intruder_since, 0);
        assert_eq!(c.last_intruder_start, 5500);
        assert_eq!(c.last_intruder_ran, 500);
        assert_eq!(
            c.intruder_text(6250),
            "last started 750 ms ago, ran 500 ms; looked for every 1000 ms"
        );

        m.terminated.clear();
        m.threads = vec![(12, 0x8888)];
        c.scan_scripts(&mut m, ME, 6500);
        assert!(m.terminated.is_empty());
        assert_eq!(c.last_intruder_start, 5500);
        assert_eq!(c.intruder_since, 0);

        let (mut c, mut m) = on_state(&[]);
        m.threads = vec![(33, 0x5555)];
        c.kill = vec![0x5555];
        for i in 0..101u64 {
            c.scan_scripts(&mut m, ME, 1000 + i);
        }
        assert_eq!(c.killed, 101);
        assert_eq!(m.terminated.len(), 101);
        let tally: Vec<&String> = m
            .logs
            .iter()
            .filter(|l| l.contains("times so far"))
            .collect();
        assert_eq!(tally.len(), 2);
        assert_eq!(
            *tally[0],
            "freeroam: ended script 00005555 (thread 33), 1 times so far"
        );
        assert_eq!(
            *tally[1],
            "freeroam: ended script 00005555 (thread 33), 101 times so far"
        );
    }

    #[test]
    fn place_alternates_entity_and_teleport_and_times_out() {
        let (mut c, mut m) = on_state(&[("freeroam_spawn", "0,0,0,90")]);
        m.coords = [1.0, 1.0, 0.0];
        c.place(&mut m, ME, 100);
        assert!(c.placed);
        assert!(!c.spawn_failed);
        assert_eq!(
            m.logs,
            vec!["freeroam: at the spawn point (try 0)".to_string()]
        );
        assert_eq!(m.calls, vec!["coords ABCD".to_string()]);

        let (mut c, mut m) = on_state(&[("freeroam_spawn", "0,0,0,90")]);
        m.coords = [3.0, 0.0, 0.0];
        c.place(&mut m, ME, 500);
        assert_eq!(c.tries, 0);
        assert!(!c.placed);
        c.place(&mut m, ME, 1500);
        assert_eq!(c.tries, 1);
        c.place(&mut m, ME, 2999);
        assert_eq!(c.tries, 1);
        c.place(&mut m, ME, 3000);
        assert_eq!(c.tries, 2);
        assert_eq!(m.set_coords.len(), 1);
        assert_eq!(m.set_coords[0], (ME, [0.0, 0.0, 0.0]));
        assert_eq!(m.headings, vec![(ME, 90.0)]);
        assert_eq!(m.teleports, vec![(7, [0.0, 0.0, 0.0], 90.0)]);
        assert_eq!(
            m.calls,
            vec![
                "coords ABCD",
                "coords ABCD",
                "set_coords ABCD 0.0 0.0 0.0",
                "heading ABCD 90.0",
                "coords ABCD",
                "coords ABCD",
                "player_index",
                "teleport 7 0.0 0.0 0.0 90.0",
            ]
        );

        let (mut c, mut m) = on_state(&[("freeroam_spawn", "0,0,0,90")]);
        m.coords = [300.0, 400.0, 0.0];
        for i in 0..8u64 {
            c.place(&mut m, ME, 2000 + i * 1500);
            assert_eq!(c.tries, i as i32 + 1);
            assert!(!c.placed);
        }
        assert_eq!(m.set_coords.len(), 4);
        assert_eq!(m.teleports.len(), 4);
        m.logs.clear();
        c.place(&mut m, ME, 2000 + 8 * 1500);
        assert!(c.placed);
        assert!(c.spawn_failed);
        assert_eq!(
            m.logs,
            vec!["freeroam: could not move to the spawn point (still 500 m away)".to_string()]
        );
    }

    fn setup_missions_site(m: &mut Mock) {
        m.put_bytes(BASE + K_PLACES_SIZE_SITE, &K_PLACES_SIZE_SITE_BYTES);
        m.put_bytes(BASE + K_PLACES_GROUPS_SITE, &K_PLACES_GROUPS_SITE_BYTES);
    }

    #[test]
    fn hide_missions_walks_parent_categories_and_clears_flags() {
        let (mut c, mut m) = on_state(&[]);
        setup_missions_site(&mut m);
        m.put_u32(BASE + K_PLACES_SIZE, 1);
        let groups = 0x2000_0000u64;
        m.put_u64(BASE + K_PLACES_GROUPS, groups);
        let group = groups;
        for slot in [0u32, 8, 9, 10, 11, 12, 13, 14, 15] {
            m.put_u8(group + u64::from(slot), 0x80);
        }
        for slot in 1..=7u32 {
            m.put_u8(group + u64::from(slot), 0);
        }
        let place = |slot: u64| group + 16 + slot * u64::from(K_PLACE_SIZE);

        let p1 = place(1);
        m.put_u32(p1 + 0x18, 1);
        m.put_u64(p1 + 0x10, 0x3000_0000);
        m.put_u32(0x3000_0000, 0x1111);
        m.put_u64(0x3000_0008, 0x3000_0100);
        m.put_u32(0x3000_0100, K_CATEGORY_MISSIONS);
        m.put_u64(0x3000_0108, 0);

        let p2 = place(2);
        m.put_u32(p2 + 0x18, 3);
        m.put_u64(p2 + 0x10, 0x3000_0200);
        m.put_u32(0x3000_0200, K_CATEGORY_SIDE_JOBS);
        m.put_u64(0x3000_0208, 0);

        let p3 = place(3);
        m.put_u32(p3 + 0x18, 0);

        let p4 = place(4);
        m.put_u32(p4 + 0x18, 1);
        m.put_u64(p4 + 0x10, 0x3000_0300);
        m.put_u32(0x3000_0300, 0x9999);
        m.put_u64(0x3000_0308, 0x3000_0300);

        let p5 = place(5);
        m.put_u32(p5 + 0x18, 1);
        m.put_u64(p5 + 0x10, 0);

        let p6 = place(6);
        m.put_u32(p6 + 0x18, 1);
        m.put_u64(p6 + 0x10, 0x3000_0400);
        for i in 0..13u64 {
            let node = 0x3000_0400 + i * 0x10;
            m.put_u32(node, if i == 12 { K_CATEGORY_MISSIONS } else { 0x9999 });
            m.put_u64(
                node + 8,
                if i == 12 { 0 } else { node + 0x10 },
            );
        }

        let p7 = place(7);
        m.put_u32(p7 + 0x18, 1);
        m.put_u64(p7 + 0x10, 0x3000_0500);
        for i in 0..12u64 {
            let node = 0x3000_0500 + i * 0x10;
            m.put_u32(
                node,
                if i == 11 { K_CATEGORY_SIDE_JOBS } else { 0x9999 },
            );
            m.put_u64(
                node + 8,
                if i == 11 { 0 } else { node + 0x10 },
            );
        }

        c.hide_missions(&mut m);
        assert_eq!(c.mission_pass, 1);
        assert_eq!(c.mission_off, 3);
        assert!(!c.mission_fault);
        assert_eq!(m.u32_at(p1 + 0x18), Some(0));
        assert_eq!(m.u32_at(p2 + 0x18), Some(2));
        assert_eq!(m.u32_at(p3 + 0x18), Some(0));
        assert_eq!(m.u32_at(p4 + 0x18), Some(1));
        assert_eq!(m.u32_at(p5 + 0x18), Some(1));
        assert_eq!(m.u32_at(p6 + 0x18), Some(1));
        assert_eq!(m.u32_at(p7 + 0x18), Some(0));
        assert_eq!(
            m.logs,
            vec!["freeroam: missions: 3 of the story's and side jobs off the map and its lists (3 so far)".to_string()]
        );
        assert_eq!(
            m.calls,
            vec![
                format!("interlocked_and {:X} FFFFFFFE", p1 + 0x18),
                format!("interlocked_and {:X} FFFFFFFE", p2 + 0x18),
                format!("interlocked_and {:X} FFFFFFFE", p7 + 0x18),
            ]
        );

        m.logs.clear();
        m.calls.clear();
        c.hide_missions(&mut m);
        assert_eq!(c.mission_pass, 2);
        assert_eq!(c.mission_off, 3);
        assert!(m.logs.is_empty());
        assert!(m.calls.is_empty());
    }

    #[test]
    fn hide_missions_signature_and_table_fault_paths() {
        let (mut c, mut m) = on_state(&[]);
        c.hide_missions(&mut m);
        assert!(c.mission_fault);
        assert_eq!(c.mission_pass, 1);
        assert_eq!(
            m.logs,
            vec!["freeroam: missions: this build of the game keeps them elsewhere: they stay in the pause map's lists".to_string()]
        );
        let reads = m.reads;
        m.logs.clear();
        c.hide_missions(&mut m);
        assert_eq!(m.reads, reads);
        assert!(m.logs.is_empty());

        let (mut c, mut m) = on_state(&[]);
        setup_missions_site(&mut m);
        m.put_bytes(BASE + K_PLACES_GROUPS_SITE, &[0u8; 7]);
        c.hide_missions(&mut m);
        assert!(c.mission_fault);
        assert_eq!(
            m.logs,
            vec!["freeroam: missions: this build of the game keeps them elsewhere: they stay in the pause map's lists".to_string()]
        );

        let (mut c, mut m) = on_state(&[]);
        setup_missions_site(&mut m);
        m.put_u32(BASE + K_PLACES_SIZE, 0);
        m.put_u64(BASE + K_PLACES_GROUPS, 0);
        c.hide_missions(&mut m);
        assert!(!c.mission_fault);
        assert_eq!(c.mission_off, 0);
        assert!(m.logs.is_empty());

        let (mut c, mut m) = on_state(&[]);
        setup_missions_site(&mut m);
        m.put_u32(BASE + K_PLACES_SIZE, 4);
        m.put_u64(BASE + K_PLACES_GROUPS, 0);
        c.hide_missions(&mut m);
        assert!(!c.mission_fault);
        assert!(m.logs.is_empty());

        m.put_u32(BASE + K_PLACES_SIZE, 3);
        m.put_u64(BASE + K_PLACES_GROUPS, 0x2000_0000);
        c.hide_missions(&mut m);
        assert!(c.mission_fault);
        assert_eq!(
            m.logs,
            vec!["freeroam: missions: the game's table could not be read: they stay in the pause map's lists from now on".to_string()]
        );
        assert_eq!(c.mission_pass, 2);

        let (mut c, mut m) = on_state(&[]);
        setup_missions_site(&mut m);
        m.put_u32(BASE + K_PLACES_SIZE, 131_072);
        m.put_u64(BASE + K_PLACES_GROUPS, 0x2000_0000);
        c.hide_missions(&mut m);
        assert!(c.mission_fault);
        assert_eq!(m.logs.len(), 1);
        assert!(m.logs[0].starts_with("freeroam: missions: the game's table could not be read"));

        let (mut c, mut m) = on_state(&[]);
        setup_missions_site(&mut m);
        m.put_u32(BASE + K_PLACES_SIZE, 1);
        m.put_u64(BASE + K_PLACES_GROUPS, 0x2000_0000);
        m.fault(0x2000_0000, 1);
        c.hide_missions(&mut m);
        assert!(c.mission_fault);
        assert_eq!(m.logs.len(), 1);
        assert!(m.logs[0].starts_with("freeroam: missions: the game's table could not be read"));

        let (mut c, mut m) = on_state(&[]);
        setup_missions_site(&mut m);
        m.put_u32(BASE + K_PLACES_SIZE, 1);
        m.put_u64(BASE + K_PLACES_GROUPS, 0x2000_0000);
        m.put_u8(0x2000_0000, 0);
        m.put_u32(0x2000_0000 + 16 + 0xD0 + 0x18, 1);
        m.put_u64(0x2000_0000 + 16 + 0xD0 + 0x10, 0x3000_0000);
        m.fault(0x3000_0008, 8);
        m.put_u32(0x3000_0000, 0x1111);
        c.hide_missions(&mut m);
        assert!(c.mission_fault);
        assert_eq!(m.logs.len(), 1);
        assert!(m.logs[0].starts_with("freeroam: missions: the game's table could not be read"));

        let (mut c, mut m) = on_state(&[]);
        setup_missions_site(&mut m);
        m.put_u32(BASE + K_PLACES_SIZE, 1);
        m.put_u64(BASE + K_PLACES_GROUPS, 0x2000_0000);
        for slot in 0..16u32 {
            m.put_u8(0x2000_0000 + u64::from(slot), 0x80);
        }
        m.put_u8(0x2000_0000, 0);
        m.put_u32(0x2000_0000 + 16 + 0x18, 1);
        m.put_u64(0x2000_0000 + 16 + 0x10, 0x3000_0000);
        m.put_u32(0x3000_0000, K_CATEGORY_MISSIONS);
        m.put_u64(0x3000_0008, 0);
        m.fault(0x2000_0000 + 16 + 0x18, 4);
        c.hide_missions(&mut m);
        assert!(c.mission_fault);
        assert_eq!(m.logs.len(), 1);
    }

    fn setup_blip_base(m: &mut Mock) {
        m.put_bytes(BASE + K_BLIP_POOL_SITE, &K_BLIP_POOL_SITE_BYTES);
    }

    fn blip_pool(m: &mut Mock, storage: u64, size: u32, capacity: u32) {
        let pool = 0x4000u64;
        m.put_u64(BASE + K_BLIP_POOL, pool);
        m.put_u64(pool, storage);
        m.put_u32(pool + 8, size);
        m.put_u32(pool + 12, capacity);
    }

    fn blip_slot(
        m: &mut Mock,
        storage: u64,
        i: u64,
        id: u32,
        removing: u8,
        kind: u32,
        styles: u32,
        style: u64,
    ) {
        let b = storage + i * u64::from(K_BLIP_SIZE);
        m.put_u32(b + u64::from(K_BLIP_ID), id);
        m.put_u8(b + u64::from(K_BLIP_REMOVING), removing);
        m.put_u32(b + u64::from(K_BLIP_TYPE), kind);
        m.put_u32(b + u64::from(K_BLIP_STYLE_COUNT), styles);
        m.put_u64(b + u64::from(K_BLIP_STYLES), style);
    }

    #[test]
    fn hide_story_blips_scans_pool_and_hides_story_and_marked() {
        let (mut c, mut m) = on_state(&[]);
        setup_blip_base(&mut m);
        let storage = 0x5000u64;
        blip_pool(&mut m, storage, K_BLIP_SIZE, 6);
        m.committed.insert(storage, 5 * u64::from(K_BLIP_SIZE));
        blip_slot(&mut m, storage, 0, 0, 0, 0, 0, 0);
        blip_slot(&mut m, storage, 1, (1 << 8) | 7, 1, K_STYLE_MISSION, 1, 0x6000);
        blip_slot(&mut m, storage, 2, (2 << 8) | 5, 0, K_STYLE_MISSION, 2, 0x6100);
        blip_slot(&mut m, storage, 3, (3 << 8) | 1, 0, K_STYLE_TIMED, 2, 0x6200);
        blip_slot(&mut m, storage, 4, (4 << 8) | 2, 0, 0x1234, 1, 0x6300);
        m.put_u32(0x6100, K_MODIFIER_MISSION);
        m.put_u32(0x6104, 0x1);
        m.put_u32(0x6200, 0);
        m.put_u32(0x6204, K_MODIFIER_HIDDEN);
        m.put_u32(0x6300, K_MODIFIER_MISSION);
        m.blip_positions.insert((2 << 8) | 5, [10.0, 20.0, 30.0]);
        c.hide_story_blips(&mut m);
        assert_eq!(c.blip_pass, 1);
        assert_eq!(c.blip_hidden, 2);
        assert!(!c.blip_fault);
        assert_eq!(c.story_at, vec![[10.0, 20.0, 30.0]]);
        assert_eq!(
            m.blip_modifiers,
            vec![
                ((2 << 8) | 5, K_MODIFIER_HIDDEN),
                ((4 << 8) | 2, K_MODIFIER_HIDDEN)
            ]
        );
        assert_eq!(
            m.calls,
            vec![
                format!("blip_coords {}", (2 << 8) | 5),
                format!(
                    "blip_add_modifier {} {:X}",
                    (2 << 8) | 5,
                    K_MODIFIER_HIDDEN
                ),
                format!(
                    "blip_add_modifier {} {:X}",
                    (4 << 8) | 2,
                    K_MODIFIER_HIDDEN
                ),
            ]
        );
        assert_eq!(
            m.logs,
            vec!["freeroam: map icons: 2 of the story's hidden (2 so far)".to_string()]
        );

        m.put_u32(storage + 2 * u64::from(K_BLIP_SIZE) + 68, 3);
        m.put_u32(0x6108, K_MODIFIER_HIDDEN);
        m.put_u32(storage + 4 * u64::from(K_BLIP_SIZE) + 68, 2);
        m.put_u32(0x6304, K_MODIFIER_HIDDEN);
        m.calls.clear();
        m.logs.clear();
        m.blip_modifiers.clear();
        c.hide_story_blips(&mut m);
        assert_eq!(c.blip_pass, 2);
        assert_eq!(c.blip_hidden, 2);
        assert_eq!(c.story_at, vec![[10.0, 20.0, 30.0]]);
        assert!(m.blip_modifiers.is_empty());
        assert!(m.logs.is_empty());
        assert_eq!(
            m.calls,
            vec![format!("blip_coords {}", (2 << 8) | 5)]
        );
    }

    #[test]
    fn hide_story_blips_signature_and_pool_fault_paths() {
        let (mut c, mut m) = on_state(&[]);
        c.hide_story_blips(&mut m);
        assert!(c.blip_fault);
        assert_eq!(c.blip_pass, 1);
        assert_eq!(
            m.logs,
            vec!["freeroam: map icons: this build of the game keeps its blips elsewhere: the story's are left on the map".to_string()]
        );
        let reads = m.reads;
        m.logs.clear();
        c.hide_story_blips(&mut m);
        assert_eq!(m.reads, reads);
        assert!(m.logs.is_empty());

        let (mut c, mut m) = on_state(&[]);
        setup_blip_base(&mut m);
        m.put_u64(BASE + K_BLIP_POOL, 0);
        c.hide_story_blips(&mut m);
        assert!(!c.blip_fault);
        assert_eq!(c.blip_pass, 1);
        assert_eq!(c.blip_hidden, 0);
        assert!(m.logs.is_empty());

        let (mut c, mut m) = on_state(&[]);
        setup_blip_base(&mut m);
        c.hide_story_blips(&mut m);
        assert!(c.blip_fault);
        assert_eq!(
            m.logs,
            vec!["freeroam: map icons: the blip pool could not be read: the story's are left on the map from now on".to_string()]
        );

        for (storage, size, capacity, committed) in [
            (0u64, K_BLIP_SIZE, 4u32, Some(4 * 336u64)),
            (0x5000, 335, 4, Some(4 * 336)),
            (0x5000, K_BLIP_SIZE, 0, Some(0)),
            (0x5000, K_BLIP_SIZE, 65_537, Some(65_537 * 336)),
            (0x5000, K_BLIP_SIZE, 4, None),
        ] {
            let (mut c, mut m) = on_state(&[]);
            setup_blip_base(&mut m);
            blip_pool(&mut m, storage, size, capacity);
            if let Some(span) = committed {
                m.committed.insert(storage, span);
            }
            c.hide_story_blips(&mut m);
            assert!(c.blip_fault);
            assert_eq!(c.blip_hidden, 0);
            assert_eq!(
                m.logs,
                vec!["freeroam: map icons: the blip pool could not be read: the story's are left on the map from now on".to_string()]
            );
            m.logs.clear();
            let reads = m.reads;
            c.hide_story_blips(&mut m);
            assert_eq!(m.reads, reads);
            assert!(m.logs.is_empty());
        }

        let (mut c, mut m) = on_state(&[]);
        setup_blip_base(&mut m);
        blip_pool(&mut m, 0x5000, K_BLIP_SIZE, 1);
        m.committed.insert(0x5000, 336);
        blip_slot(&mut m, 0x5000, 0, 5, 0, K_STYLE_TIMED, 1, 0x6100);
        c.hide_story_blips(&mut m);
        assert!(c.blip_fault);
        assert_eq!(c.blip_hidden, 0);
        assert_eq!(
            m.logs,
            vec!["freeroam: map icons: the blip pool could not be read: the story's are left on the map from now on".to_string()]
        );
    }

    #[test]
    fn hide_story_blips_respects_committed_and_add_failure() {
        let (mut c, mut m) = on_state(&[]);
        setup_blip_base(&mut m);
        blip_pool(&mut m, 0x5000, K_BLIP_SIZE, 4);
        m.committed.insert(0x5000, 336);
        blip_slot(&mut m, 0x5000, 0, (5 << 8) | 1, 0, K_STYLE_MISSION, 0, 0);
        c.hide_story_blips(&mut m);
        assert_eq!(c.blip_hidden, 0);
        assert!(!c.blip_fault);
        assert!(m.logs.is_empty());
        assert!(m.calls.is_empty());

        let (mut c, mut m) = on_state(&[]);
        setup_blip_base(&mut m);
        blip_pool(&mut m, 0x5000, K_BLIP_SIZE, 1);
        m.committed.insert(0x5000, 336);
        blip_slot(&mut m, 0x5000, 0, 5, 0, K_STYLE_MISSION, 0, 0);
        m.blip_add_ok = false;
        c.hide_story_blips(&mut m);
        assert_eq!(c.blip_hidden, 0);
        assert!(!c.blip_fault);
        assert!(m.logs.is_empty());
        assert_eq!(c.story_at, vec![[0.0, 0.0, 0.0]]);
        assert_eq!(m.blip_modifiers, vec![(5, K_MODIFIER_HIDDEN)]);
        assert_eq!(
            m.calls,
            vec![
                "blip_coords 5".to_string(),
                format!("blip_add_modifier 5 {:X}", K_MODIFIER_HIDDEN),
            ]
        );
    }

    #[test]
    fn add_story_at_dedupes_within_one_metre_and_caps_at_64() {
        let (mut c, _m) = on_state(&[]);
        c.add_story_at([10.0, 20.0, 5.0]);
        c.add_story_at([10.5, 20.0, 999.0]);
        assert_eq!(c.story_at.len(), 1);
        c.add_story_at([11.0, 20.0, 0.0]);
        assert_eq!(c.story_at.len(), 2);
        for i in 0..100 {
            c.add_story_at([100.0 + i as f32 * 10.0, 0.0, 0.0]);
        }
        assert_eq!(c.story_at.len(), 64);
        assert_eq!(c.story_at[0], [10.0, 20.0, 5.0]);
        assert_eq!(c.story_at[1], [11.0, 20.0, 0.0]);
    }

    #[test]
    fn step_handoff_restores_once_and_resets_placement() {
        let (mut c, mut m) = on_state(&[("freeroam_spawn", "10,20,30,45")]);
        c.answered = true;
        c.blip_fault = true;
        c.mission_fault = true;
        m.threads = vec![(5, K_PROLOGUE)];
        m.coords = [10.0, 20.0, 30.0];
        c.step(&mut m, ME, 1000);
        assert!(m.calls.is_empty());
        c.step(&mut m, ME, 4000);
        assert_eq!(c.up_at, 4000);
        assert_eq!(c.killed, 1);
        assert!(c.placed);
        assert_eq!(c.tries, 0);
        assert!(c.story_handoff.done());
        assert_eq!(
            m.calls,
            vec![
                "terminate 5",
                "max_wanted 0",
                "clear_wanted ABCD",
                "render_cams false",
                "clear_tasks ABCD",
                "freeze ABCD false",
                "coords ABCD",
            ]
        );
        assert_eq!(
            m.logs,
            vec![
                "freeroam: ended script F024C932 (thread 5), 1 times so far".to_string(),
                "freeroam: script cameras off, player tasks cleared".to_string(),
                "freeroam: at the spawn point (try 0)".to_string(),
            ]
        );

        m.calls.clear();
        m.logs.clear();
        c.step(&mut m, ME, 5000);
        assert_eq!(c.killed, 2);
        assert_eq!(c.prologue_kept, 1);
        assert_eq!(
            m.calls,
            vec!["terminate 5", "max_wanted 0", "clear_wanted ABCD"]
        );
        assert_eq!(
            m.logs,
            vec!["freeroam: the prologue (thread 5) is still running after it was ended: this game does not let it go".to_string()]
        );
        assert_eq!(m.render_cams.len(), 1);
        assert_eq!(m.cleared_tasks.len(), 1);
        assert_eq!(m.frozen.len(), 1);
    }

    #[test]
    fn step_wanted_and_blip_scan_cadence() {
        let (mut c, mut m) = on_state(&[("freeroam_wanted", "1")]);
        c.answered = true;
        setup_missions_site(&mut m);
        m.put_u32(BASE + K_PLACES_SIZE, 0);
        m.put_u64(BASE + K_PLACES_GROUPS, 0);
        setup_blip_base(&mut m);
        m.put_u64(BASE + K_BLIP_POOL, 0);
        c.step(&mut m, ME, 1000);
        c.step(&mut m, ME, 4000);
        assert_eq!(c.up_at, 4000);
        assert_eq!(c.blip_next, 6000);
        assert_eq!(c.blip_pass, 1);
        assert_eq!(c.mission_pass, 1);
        assert!(m.wanted_max.is_empty());
        assert!(m.wanted_cleared.is_empty());
        assert!(m.logs.is_empty());

        c.wanted = false;
        let reads = m.reads;
        c.step(&mut m, ME, 4001);
        assert_eq!(c.last_wanted, 4001);
        assert_eq!(m.wanted_max, vec![0]);
        assert_eq!(m.wanted_cleared, vec![ME]);
        assert_eq!(m.reads, reads);
        assert_eq!(c.blip_pass, 1);
        assert_eq!(c.mission_pass, 1);

        c.step(&mut m, ME, 4500);
        assert_eq!(m.wanted_max.len(), 1);
        assert_eq!(m.wanted_cleared.len(), 1);
        c.step(&mut m, ME, 5001);
        assert_eq!(m.wanted_max.len(), 2);
        assert_eq!(m.wanted_cleared.len(), 2);
        assert_eq!(c.blip_pass, 1);
        assert_eq!(c.mission_pass, 1);
        c.step(&mut m, ME, 5999);
        assert_eq!(c.blip_pass, 1);
        assert_eq!(c.mission_pass, 1);
        c.step(&mut m, ME, 6000);
        assert_eq!(c.blip_pass, 2);
        assert_eq!(c.mission_pass, 2);
        assert_eq!(c.blip_next, 8000);
        assert_eq!(m.wanted_max.len(), 2);
        assert!(m.logs.is_empty());
        c.step(&mut m, ME, 6001);
        assert_eq!(m.wanted_max.len(), 3);
    }

    #[test]
    fn report_reports_prologue_and_spawn_once_after_30_seconds() {
        let (mut c, mut m) = on_state(&[]);
        m.coords = [300.4, 400.6, 500.0];
        c.up_at = 1000;
        c.prologue_ended = 0;
        c.answered = true;
        c.threads = vec![(1, 0xAAAA), (2, 0xBBBB)];
        c.killed = 4;
        c.report(&mut m, ME, 30_999);
        assert!(!c.reported);
        assert!(m.logs.is_empty());
        c.report(&mut m, ME, 31_000);
        assert!(c.reported);
        assert_eq!(
            m.logs,
            vec!["freeroam: start report: prologue (F024C932) never seen (this game did not start it: a save past it, or a game whose prologue is another script); spawn: the server has none (the player stays where the game put them); at 300 401 500; 2 scripts running, 4 ended in all".to_string()]
        );
        c.report(&mut m, ME, 99_000);
        assert_eq!(m.logs.len(), 1);
    }

    #[test]
    fn report_covers_prologue_kept_and_all_spawn_texts() {
        let (mut c, mut m) = on_state(&[]);
        m.coords = [10.0, 20.0, 30.0];
        c.up_at = 1000;
        c.prologue_ended = 3;
        c.prologue_first = 1500;
        c.prologue_kept = 2;
        c.placed = true;
        c.spawn_failed = true;
        c.killed = 7;
        c.report(&mut m, ME, 31_000);
        assert_eq!(
            m.logs,
            vec!["freeroam: start report: prologue (F024C932) ended 3 times, first 500 ms after the world was up, BUT it kept running after it was ended; spawn: could not move there; at 10 20 30; 0 scripts running, 7 ended in all".to_string()]
        );

        let (mut c, mut m) = on_state(&[]);
        m.coords = [10.0, 20.0, 30.0];
        c.up_at = 1000;
        c.prologue_ended = 1;
        c.prologue_first = 2000;
        c.have_local_spawn = true;
        c.report(&mut m, ME, 31_000);
        assert_eq!(
            m.logs,
            vec!["freeroam: start report: prologue (F024C932) ended 1 times, first 1000 ms after the world was up, it stays ended; spawn: still moving there; at 10 20 30; 0 scripts running, 0 ended in all".to_string()]
        );

        let (mut c, mut m) = on_state(&[]);
        m.coords = [0.0, 0.0, 0.0];
        c.up_at = 1000;
        c.placed = true;
        c.report(&mut m, ME, 31_000);
        assert!(m.logs[0].contains("; spawn: at the server's spawn point; at 0 0 0; 0 scripts running, 0 ended in all"));

        let (mut c, mut m) = on_state(&[]);
        c.up_at = 1000;
        c.server_spawn = true;
        c.report(&mut m, ME, 31_000);
        assert!(m.logs[0].contains("; spawn: still moving there;"));

        let (mut c, mut m) = on_state(&[]);
        c.up_at = 1000;
        c.report(&mut m, ME, 31_000);
        assert!(m.logs[0].contains("; spawn: the server did not answer;"));
    }

    #[test]
    fn intruder_text_and_set_kill_ms() {
        let c = Freeroam::new();
        assert_eq!(c.intruder_text(0), "none to end");
        let (mut c, _m) = on_state(&[]);
        assert_eq!(c.intruder_text(0), "none seen yet");
        c.set_kill_ms(123);
        assert_eq!(c.kill_ms, 123);
        c.last_intruder_start = 1000;
        c.last_intruder_ran = 250;
        c.intruder_since = 0;
        assert_eq!(
            c.intruder_text(1500),
            "last started 500 ms ago, ran 250 ms; looked for every 123 ms"
        );
        c.intruder_since = 2000;
        assert_eq!(
            c.intruder_text(1500),
            "last started 500 ms ago, ran 250 ms (one is running now); looked for every 123 ms"
        );
        c.on = false;
        assert_eq!(c.intruder_text(1500), "none to end");
        c.on = true;
        c.kill.clear();
        assert_eq!(c.intruder_text(1500), "none to end");
    }
}
