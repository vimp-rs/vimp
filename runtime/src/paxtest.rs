use crate::natives::joaat_str;
use crate::passenger::EnterOpts;
use std::collections::{BTreeMap, VecDeque};

pub const K_ENTITY_PLAYER: u8 = 1;
pub const K_ENTITY_VEHICLE: u8 = 2;
pub const K_TASK_ENTER_VEHICLE: u32 = 0x950B_6492;
pub const K_TASK_LIMIT: i32 = 700;
pub const K_CONTROLS: [&str; 10] = [
    "INPUT_VEH_SHUFFLE",
    "INPUT_ENTER",
    "INPUT_VEH_EXIT",
    "INPUT_VEH_ACCELERATE",
    "INPUT_VEH_BRAKE",
    "INPUT_VEH_HANDBRAKE",
    "INPUT_VEH_MOVE_UD",
    "INPUT_VEH_MOVE_LR",
    "INPUT_JUMP",
    "INPUT_SPRINT",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub net: u16,
    pub kind: u8,
    pub spawned: bool,
    pub ped: u64,
    pub veh_net: u16,
    pub seat: i8,
}

pub trait Host {
    fn dev(&mut self) -> bool;
    fn player_name(&mut self) -> String;
    fn plugin_dir(&mut self) -> String;
    fn enter_lock_door(&mut self) -> bool;
    fn set_enter_lock_door(&mut self, on: bool);
    fn passenger_stay(&mut self) -> bool;
    fn set_passenger_stay(&mut self, on: bool);
    fn phone_off(&mut self) -> bool;
    fn set_phone_off(&mut self, on: bool);
    fn guard_mode(&mut self) -> i32;
    fn set_guard_mode(&mut self, mode: i32);
    fn copy_mode(&mut self) -> i32;
    fn set_copy_mode(&mut self, mode: i32);
    fn log(&mut self, line: &str);
    fn file_size(&mut self, path: &str) -> Option<u64>;
    fn read_file_from(&mut self, path: &str, from: u64) -> Vec<u8>;
    fn ped_valid(&mut self, me: u64) -> bool;
    fn ped_in_any_vehicle(&mut self, me: u64) -> bool;
    fn clear_ped_tasks_immediately(&mut self, me: u64);
    fn set_entity_coords_no_offset(&mut self, me: u64, at: [f32; 3]);
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn entity_heading(&mut self, entity: u64) -> f32;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn entity_speed(&mut self, entity: u64) -> f32;
    fn remotes(&mut self) -> Vec<Remote>;
    fn passenger_driver_other(&mut self, v: u64) -> bool;
    fn ped_in_seat(&mut self, v: u64, seat: i32) -> u64;
    fn ped_in_vehicle(&mut self, ped: u64, v: u64) -> bool;
    fn passenger_car(&mut self) -> u64;
    fn passenger_seat(&mut self) -> i32;
    fn passenger_pend_car(&mut self) -> u64;
    fn passenger_jack_stops(&mut self) -> i32;
    fn passenger_reset(&mut self);
    fn passenger_enter_nearest(&mut self, me: u64, now: u64, o: &EnterOpts) -> bool;
    fn guarded_entering(&mut self, me: u64) -> (u64, i32);
    fn script_task_status(&mut self, me: u64, hash: u32) -> i32;
    fn vehicle_door_open(&mut self, v: u64, door: i32) -> bool;
    fn vehicle_for(&mut self, net: u16) -> u64;
    fn relationship(&mut self, me: u64, copy: u64) -> i32;
    fn ped_being_jacked(&mut self, ped: u64) -> bool;
    fn ped_jacking(&mut self, me: u64) -> bool;
    fn control_normal(&mut self, group: i32, action: u32) -> f32;
    fn task_active(&mut self, me: u64, task: i32) -> bool;
    fn enter_stop(&mut self) -> Option<(String, u64)>;
    fn intruder_text(&mut self, now: u64) -> String;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub name: String,
    pub n: i32,
    pub o: EnterOpts,
    pub lock: bool,
    pub stay: bool,
    pub phone: bool,
    pub guard: i32,
    pub copy: i32,
    pub hold_ms: i32,
}

impl Default for Run {
    fn default() -> Self {
        Run {
            name: String::new(),
            n: 10,
            o: EnterOpts::default(),
            lock: true,
            stay: true,
            phone: true,
            guard: 7,
            copy: 8,
            hold_ms: 10000,
        }
    }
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

fn atof_prefix(text: &str) -> f32 {
    float_prefix(text).map(|(v, _)| v as f64 as f32).unwrap_or(0.0)
}

pub fn parse(line: &str) -> Run {
    let mut r = Run::default();
    for w in line.split(' ').filter(|w| !w.is_empty()) {
        let Some(eq) = w.find('=') else {
            continue;
        };
        let k = &w[..eq];
        let v = &w[eq + 1..];
        match k {
            "name" => r.name = v.to_string(),
            "n" => r.n = atoi_prefix(v).clamp(1, 100),
            "warp" => r.o.warp = v == "1",
            "flags" => r.o.flags = atoi_prefix(v),
            "speed" => r.o.speed = atof_prefix(v),
            "timeout" => r.o.timeout_ms = atoi_prefix(v),
            "wait_driver" => r.o.wait_driver = v == "1",
            "lock" => r.lock = v != "0",
            "stay" => r.stay = v != "0",
            "phone" => r.phone = v != "0",
            "guard" => r.guard = atoi_prefix(v),
            "hold" => r.hold_ms = atoi_prefix(v).clamp(1000, 60000),
            "copy" => r.copy = atoi_prefix(v),
            "warp_above" => r.o.warp_above = atof_prefix(v),
            _ => {}
        }
    }
    if r.name.is_empty() {
        r.name = "unnamed".to_string();
    }
    r
}

#[derive(Debug, Clone)]
pub struct Paxtest {
    file: String,
    read_at: u64,
    read_pos: u64,
    said: bool,
    queue: VecDeque<Run>,
    on: bool,
    run: Run,
    k: i32,
    ok: i32,
    phase: i32,
    at: u64,
    fired: u64,
    seated_at: u64,
    wheel_at: u64,
    was_in: bool,
    saw_entering: bool,
    max_speed: f32,
    last_task: i32,
    still_since: u64,
    jack_since: u64,
    wheel_lost_at: u64,
    jack_seen: i32,
    trace_was: String,
    car: u64,
    seat: i32,
    tally: BTreeMap<String, i32>,
    lock_was: bool,
    stay_was: bool,
    phone_was: bool,
    guard_was: i32,
    copy_was: i32,
    goto_on: bool,
    goto_at: [f32; 3],
    no_car_said: u64,
}

impl Default for Paxtest {
    fn default() -> Self {
        Paxtest {
            file: String::new(),
            read_at: 0,
            read_pos: 0,
            said: false,
            queue: VecDeque::new(),
            on: false,
            run: Run::default(),
            k: 0,
            ok: 0,
            phase: 0,
            at: 0,
            fired: 0,
            seated_at: 0,
            wheel_at: 0,
            was_in: false,
            saw_entering: false,
            max_speed: 0.0,
            last_task: -1,
            still_since: 0,
            jack_since: 0,
            wheel_lost_at: 0,
            jack_seen: 0,
            trace_was: String::new(),
            car: 0,
            seat: -3,
            tally: BTreeMap::new(),
            lock_was: true,
            stay_was: true,
            phone_was: true,
            guard_was: 7,
            copy_was: 0,
            goto_on: false,
            goto_at: [0.0, 0.0, 0.0],
            no_car_said: 0,
        }
    }
}

impl Paxtest {
    pub fn new() -> Self {
        Paxtest::default()
    }

    fn read_file<H: Host>(&mut self, host: &mut H, now: u64) {
        if now < self.read_at {
            return;
        }
        self.read_at = now.wrapping_add(500);
        if self.file.is_empty() {
            let who: String = host
                .player_name()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            self.file = if who.is_empty() {
                "vimp-paxtest.txt".to_string()
            } else {
                format!("vimp-paxtest-{}.txt", who)
            };
        }
        let path = format!("{}{}", host.plugin_dir(), self.file);
        let Some(size) = host.file_size(&path) else {
            return;
        };
        if !self.said {
            self.said = true;
            host.log(&format!("paxtest: reading {}", self.file));
        }
        if size < self.read_pos {
            self.read_pos = 0;
        }
        let text = if size > self.read_pos {
            host.read_file_from(&path, self.read_pos)
        } else {
            Vec::new()
        };
        let Some(end) = text.iter().rposition(|&b| b == b'\n') else {
            return;
        };
        self.read_pos += end as u64 + 1;
        let mut at = 0usize;
        while at <= end {
            let nl = text[at..=end]
                .iter()
                .position(|&b| b == b'\n')
                .map(|p| at + p)
                .unwrap_or(end);
            let mut raw = text[at..nl].to_vec();
            at = nl + 1;
            while let Some(&last) = raw.last() {
                if last == b'\r' || last == b' ' {
                    raw.pop();
                } else {
                    break;
                }
            }
            if raw.len() >= 3 && raw[0] == 0xEF {
                raw.drain(0..3);
            }
            let line = String::from_utf8_lossy(&raw).into_owned();
            if let Some(rest) = line.strip_prefix("paxgoto ") {
                let mut pos = 0usize;
                let mut got = 0usize;
                for i in 0..3 {
                    if let Some((v, used)) = float_prefix(&rest[pos..]) {
                        self.goto_at[i] = v;
                        pos += used;
                        got += 1;
                    } else {
                        break;
                    }
                }
                if got == 3 {
                    self.goto_on = true;
                }
                host.log(&format!("paxtest: queued: {}", line));
                continue;
            }
            if !line.starts_with("paxtest") {
                continue;
            }
            self.queue.push_back(parse(&line));
            host.log(&format!("paxtest: queued: {}", line));
        }
    }

    fn player_car<H: Host>(host: &mut H, me: u64) -> u64 {
        let at = host.entity_coords(me);
        let mut best = 0u64;
        let mut best_d = 1e9f32;
        let mut remotes = host.remotes();
        remotes.sort_by_key(|r| r.net);
        for r in remotes {
            if r.kind != K_ENTITY_VEHICLE || !r.spawned || r.net >= 0xFF00 {
                continue;
            }
            if !host.entity_exists(r.ped) {
                continue;
            }
            if !host.passenger_driver_other(r.ped) {
                continue;
            }
            let c = host.entity_coords(r.ped);
            let d = (c[0] - at[0]) * (c[0] - at[0]) + (c[1] - at[1]) * (c[1] - at[1]);
            if d < best_d {
                best_d = d;
                best = r.ped;
            }
        }
        best
    }

    fn my_seat<H: Host>(host: &mut H, me: u64, v: u64) -> i32 {
        for s in -1..8 {
            if host.ped_in_seat(v, s) == me {
                return s;
            }
        }
        -3
    }

    fn start_run<H: Host>(&mut self, host: &mut H) {
        self.run = self.queue.pop_front().unwrap();
        self.on = true;
        self.k = 0;
        self.ok = 0;
        self.phase = 0;
        self.tally.clear();
        self.lock_was = host.enter_lock_door();
        self.stay_was = host.passenger_stay();
        self.phone_was = host.phone_off();
        self.guard_was = host.guard_mode();
        host.set_guard_mode(self.run.guard);
        self.copy_was = host.copy_mode();
        host.set_copy_mode(self.run.copy);
        host.set_enter_lock_door(self.run.lock);
        host.set_passenger_stay(self.run.stay);
        host.set_phone_off(self.run.phone);
        host.log(&format!(
            "paxtest: {}: copy {} warp_above {:.1}",
            self.run.name,
            self.run.copy,
            f64::from(self.run.o.warp_above)
        ));
        host.log(&format!(
            "paxtest: {}: guard {}, {} tries, {} flags {} speed {:.1} timeout {} wait_driver {} lock {} stay {} phone {}",
            self.run.name,
            self.run.guard,
            self.run.n,
            if self.run.o.warp { "warp" } else { "walk" },
            self.run.o.flags,
            f64::from(self.run.o.speed),
            self.run.o.timeout_ms,
            i32::from(self.run.o.wait_driver),
            i32::from(self.run.lock),
            i32::from(self.run.stay),
            i32::from(self.run.phone)
        ));
    }

    fn end_try<H: Host>(&mut self, host: &mut H, now: u64, what: &str, detail: &str) {
        if what == "OK" {
            self.ok += 1;
        }
        *self.tally.entry(what.to_string()).or_insert(0) += 1;
        let speed = if host.entity_exists(self.car) {
            host.entity_speed(self.car)
        } else {
            -1.0
        };
        let seated = if host.entity_exists(self.car) {
            i32::from(host.ped_in_seat(self.car, -1) != 0)
        } else {
            -1
        };
        let our_code = match host.enter_stop() {
            Some((by, at)) if at >= self.fired => by,
            _ => "nothing".to_string(),
        };
        let scripts = host.intruder_text(now);
        host.log(&format!(
            "paxtest: {} #{} {} after {} ms: {} | enter task {}, entering seen {}, our max speed {:.1} m/s | car speed {:.1} m/s, driver's copy seated {}, our code: {} | scripts: {}",
            self.run.name,
            self.k + 1,
            what,
            now.wrapping_sub(self.fired),
            detail,
            self.last_task,
            i32::from(self.saw_entering),
            f64::from(self.max_speed),
            f64::from(speed),
            seated,
            our_code,
            scripts
        ));
        self.k += 1;
        self.phase = 0;
        self.at = now.wrapping_add(1000);
        if self.k >= self.run.n {
            let mut t = String::new();
            for (w, c) in &self.tally {
                if !t.is_empty() {
                    t.push_str(", ");
                }
                t.push_str(&format!("{} {}", w, c));
            }
            host.log(&format!(
                "paxtest: {} done {}/{} ({})",
                self.run.name, self.ok, self.run.n, t
            ));
            host.set_enter_lock_door(self.lock_was);
            host.set_passenger_stay(self.stay_was);
            host.set_phone_off(self.phone_was);
            host.set_guard_mode(self.guard_was);
            host.set_copy_mode(self.copy_was);
            self.on = false;
        }
    }

    fn control_text(v: f32) -> String {
        let s = format!("{:.6}", f64::from(v));
        s.chars().take(4).collect()
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if !host.dev() || !host.ped_valid(me) {
            return;
        }
        self.read_file(host, now);
        if self.goto_on && !self.on {
            self.goto_on = false;
            if host.ped_in_any_vehicle(me) {
                host.clear_ped_tasks_immediately(me);
            }
            host.set_entity_coords_no_offset(me, self.goto_at);
            host.log(&format!(
                "paxtest: moved to {:.1} {:.1} {:.1}",
                f64::from(self.goto_at[0]),
                f64::from(self.goto_at[1]),
                f64::from(self.goto_at[2])
            ));
        }
        if !self.on {
            if self.queue.is_empty() {
                return;
            }
            self.start_run(host);
            self.at = now;
        }
        if now < self.at {
            return;
        }
        if self.phase == 0 {
            let v = Self::player_car(host, me);
            if v == 0 {
                self.at = now.wrapping_add(1000);
                if now.wrapping_sub(self.no_car_said) > 10000 {
                    self.no_car_said = now;
                    host.log("paxtest: no car driven by a player in sight; waiting");
                }
                return;
            }
            if host.ped_in_any_vehicle(me) || host.passenger_car() != 0 {
                host.clear_ped_tasks_immediately(me);
                host.passenger_reset();
            }
            let c = host.entity_coords(v);
            let h = host.entity_heading(v) * 0.01745329252f32;
            host.set_entity_coords_no_offset(
                me,
                [c[0] + 3.0 * h.cos(), c[1] + 3.0 * h.sin(), c[2] + 0.5],
            );
            self.car = v;
            self.phase = 1;
            self.at = now.wrapping_add(2500);
            return;
        }
        if self.phase == 1 {
            self.fired = now;
            self.seated_at = 0;
            self.wheel_at = 0;
            self.was_in = false;
            self.saw_entering = false;
            self.max_speed = 0.0;
            self.last_task = -1;
            self.still_since = 0;
            self.trace_was.clear();
            self.jack_since = 0;
            self.jack_seen = 0;
            self.wheel_lost_at = 0;
            if !host.passenger_enter_nearest(me, now, &self.run.o) {
                self.end_try(host, now, "NOCAR", "enterNearest found no seat");
                return;
            }
            self.car = host.passenger_car();
            self.seat = host.passenger_seat();
            self.phase = 2;
            return;
        }
        if !host.entity_exists(self.car) {
            self.end_try(host, now, "EJECT", "the car is gone");
            return;
        }
        let inside = host.ped_in_vehicle(me, self.car);
        let s = if inside {
            Self::my_seat(host, me, self.car)
        } else {
            -3
        };
        let (ent, _ent_seat) = host.guarded_entering(me);
        let entering = ent != 0 && ent == self.car;
        let waiting = host.passenger_pend_car() != 0;
        self.saw_entering |= entering;
        self.last_task = host.script_task_status(me, K_TASK_ENTER_VEHICLE);
        let sp = host.entity_speed(me);
        if sp > self.max_speed {
            self.max_speed = sp;
        }
        if sp < 0.3 {
            if self.still_since == 0 {
                self.still_since = now;
            }
        } else {
            self.still_since = 0;
        }
        let d = host.ped_in_seat(self.car, -1);
        let mut who = if d == 0 {
            "none"
        } else if d == me {
            "us"
        } else {
            "other"
        }
        .to_string();
        let mut copy = 0u64;
        let mut remotes = host.remotes();
        remotes.sort_by_key(|r| r.net);
        for r in &remotes {
            if r.kind == K_ENTITY_PLAYER
                && r.spawned
                && r.veh_net != 0
                && host.vehicle_for(r.veh_net) == self.car
                && r.seat < 0
            {
                copy = r.ped;
            }
        }
        if d != 0 && d == copy {
            who = "copy".to_string();
        }
        let d0 = host.vehicle_door_open(self.car, 0);
        let d1 = host.vehicle_door_open(self.car, 1);
        let rel = if copy != 0 {
            host.relationship(me, copy)
        } else {
            -1
        };
        let copy_in = if copy != 0 {
            i32::from(host.ped_in_vehicle(copy, self.car))
        } else {
            -1
        };
        let copy_jacked = if copy != 0 {
            i32::from(host.ped_being_jacked(copy))
        } else {
            -1
        };
        let us_jacking = i32::from(host.ped_jacking(me));
        let t = format!(
            "wheel {}, rel {}, copy in car {} being jacked {} | us seat {} jacking {} entering {} | doors open {} {}",
            who,
            rel,
            copy_in,
            copy_jacked,
            s,
            us_jacking,
            i32::from(entering),
            i32::from(d0),
            i32::from(d1)
        );
        if self.trace_was != t {
            self.trace_was = t;
            let mut keys = String::new();
            for k in K_CONTROLS {
                let v = host.control_normal(0, joaat_str(k));
                if v != 0.0 {
                    keys.push_str(&format!(" {}={}", &k[6..], Self::control_text(v)));
                }
            }
            let mut tasks = String::new();
            for i in 0..K_TASK_LIMIT {
                if host.task_active(me, i) {
                    tasks.push(' ');
                    tasks.push_str(&i.to_string());
                }
            }
            host.log(&format!(
                "paxtest: {} #{} +{} ms: {} | our tasks:{} | controls:{}",
                self.run.name,
                self.k + 1,
                now.wrapping_sub(self.fired),
                self.trace_was,
                tasks,
                if keys.is_empty() { " none".to_string() } else { keys }
            ));
        }
        let jacking = inside && host.ped_jacking(me);
        if jacking && self.jack_since == 0 {
            self.jack_seen += 1;
        }
        self.jack_since = if jacking {
            if self.jack_since != 0 {
                self.jack_since
            } else {
                now
            }
        } else {
            0
        };
        let copy_at_wheel = self.trace_was.starts_with("wheel copy");
        if inside && !copy_at_wheel {
            if self.wheel_lost_at == 0 {
                self.wheel_lost_at = now;
            }
            if now.wrapping_sub(self.wheel_lost_at) >= 1000 {
                self.end_try(
                    host,
                    now,
                    "PULLED",
                    "the driver's copy off the wheel 1 s while we sit",
                );
                return;
            }
        } else {
            self.wheel_lost_at = 0;
        }
        if inside {
            self.was_in = true;
            if s == self.seat {
                self.wheel_at = 0;
                if self.seated_at == 0 {
                    self.seated_at = now;
                }
                if now.wrapping_sub(self.seated_at) >= self.run.hold_ms as u64 {
                    let detail = format!(
                        "in seat {} {} s, the copy at the wheel (pulls started {}, stopped by the guard {})",
                        s,
                        self.run.hold_ms / 1000,
                        self.jack_seen,
                        host.passenger_jack_stops()
                    );
                    self.end_try(host, now, "OK", &detail);
                    return;
                }
            } else {
                self.seated_at = 0;
                if s == -1 {
                    if self.wheel_at == 0 {
                        self.wheel_at = now;
                    }
                    if now.wrapping_sub(self.wheel_at) >= 1500 {
                        let detail = format!("at the wheel 1.5 s (asked seat {})", self.seat);
                        self.end_try(host, now, "WHEEL", &detail);
                        return;
                    }
                }
            }
        } else if self.was_in {
            self.end_try(host, now, "EJECT", "out of the car after sitting in it");
            return;
        } else if !entering
            && !waiting
            && !self.run.o.warp
            && now.wrapping_sub(self.fired) > 400
            && (self.last_task == 7 || self.last_task < 0)
            && self.still_since != 0
            && now.wrapping_sub(self.still_since) > 600
        {
            self.end_try(host, now, "CANCEL", "on foot, not getting in");
            return;
        }
        let limit = (self.run.o.timeout_ms as u64)
            .wrapping_add(self.run.hold_ms as u64)
            .wrapping_add(5000);
        if now.wrapping_sub(self.fired) > limit {
            let detail = if entering {
                "still getting in".to_string()
            } else if inside {
                format!("in seat {}", s)
            } else {
                "on foot".to_string()
            };
            self.end_try(host, now, "TIMEOUT", &detail);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::passenger::EnterOpts;
    use std::collections::{BTreeMap, BTreeSet};

    const ME: u64 = 0xABCD;
    const CAR: u64 = 0x5000;
    const COPY: u64 = 0x9001;
    const OTHER: u64 = 0x9002;

    #[derive(Debug, Clone)]
    struct Mock {
        dev: bool,
        name: String,
        dir: String,
        lock: bool,
        stay: bool,
        phone: bool,
        guard: i32,
        copy: i32,
        logs: Vec<String>,
        file_present: bool,
        file: Vec<u8>,
        file_size_paths: Vec<String>,
        file_reads: Vec<(String, u64)>,
        ped_valid: bool,
        in_any_vehicle: bool,
        passenger_car: u64,
        passenger_seat: i32,
        passenger_pend_car: u64,
        passenger_jack_stops: i32,
        enter_ok: bool,
        enter_car: u64,
        enter_seat: i32,
        entering: (u64, i32),
        task_status: i32,
        remotes: Vec<Remote>,
        driver_other: BTreeSet<u64>,
        exists: BTreeSet<u64>,
        coords: BTreeMap<u64, [f32; 3]>,
        headings: BTreeMap<u64, f32>,
        speeds: BTreeMap<u64, f32>,
        seats: BTreeMap<(u64, i32), u64>,
        in_vehicle: BTreeSet<(u64, u64)>,
        doors: BTreeMap<(u64, i32), bool>,
        vehicle_for_map: BTreeMap<u16, u64>,
        rel: BTreeMap<u64, i32>,
        being_jacked: BTreeSet<u64>,
        jacking: bool,
        controls: BTreeMap<u32, f32>,
        active_tasks: BTreeSet<i32>,
        enter_stop: Option<(String, u64)>,
        intruder: String,
        calls: Vec<String>,
        rel_calls: Vec<(u64, u64)>,
        task_queries: usize,
        control_queries: usize,
        jacking_calls: usize,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                dev: true,
                name: "tester".to_string(),
                dir: "C:\\vimp\\".to_string(),
                lock: true,
                stay: true,
                phone: true,
                guard: 7,
                copy: 8,
                logs: Vec::new(),
                file_present: false,
                file: Vec::new(),
                file_size_paths: Vec::new(),
                file_reads: Vec::new(),
                ped_valid: true,
                in_any_vehicle: false,
                passenger_car: 0,
                passenger_seat: -3,
                passenger_pend_car: 0,
                passenger_jack_stops: 0,
                enter_ok: false,
                enter_car: 0,
                enter_seat: -3,
                entering: (0, -3),
                task_status: 7,
                remotes: Vec::new(),
                driver_other: BTreeSet::new(),
                exists: BTreeSet::new(),
                coords: BTreeMap::new(),
                headings: BTreeMap::new(),
                speeds: BTreeMap::new(),
                seats: BTreeMap::new(),
                in_vehicle: BTreeSet::new(),
                doors: BTreeMap::new(),
                vehicle_for_map: BTreeMap::new(),
                rel: BTreeMap::new(),
                being_jacked: BTreeSet::new(),
                jacking: false,
                controls: BTreeMap::new(),
                active_tasks: BTreeSet::new(),
                enter_stop: None,
                intruder: String::new(),
                calls: Vec::new(),
                rel_calls: Vec::new(),
                task_queries: 0,
                control_queries: 0,
                jacking_calls: 0,
            }
        }

        fn write_bytes(&mut self, bytes: Vec<u8>) {
            self.file_present = true;
            self.file = bytes;
        }

        fn write_file(&mut self, text: &str) {
            self.write_bytes(text.as_bytes().to_vec());
        }

        fn add_car(&mut self, id: u64, at: [f32; 3], driver: bool) {
            self.exists.insert(id);
            self.coords.insert(id, at);
            if driver {
                self.driver_other.insert(id);
            }
        }
    }

    fn watching(line: &str) -> (Paxtest, Mock) {
        let mut c = Paxtest::new();
        c.on = true;
        c.phase = 2;
        c.run = parse(line);
        c.car = CAR;
        c.seat = 1;
        c.fired = 1000;
        c.at = 0;
        let mut m = Mock::new();
        m.exists.insert(CAR);
        (c, m)
    }

    fn remote_player(net: u16, ped: u64, veh_net: u16, seat: i8) -> Remote {
        Remote {
            net,
            kind: K_ENTITY_PLAYER,
            spawned: true,
            ped,
            veh_net,
            seat,
        }
    }

    fn remote_vehicle(net: u16, ped: u64) -> Remote {
        Remote {
            net,
            kind: K_ENTITY_VEHICLE,
            spawned: true,
            ped,
            veh_net: 0,
            seat: 0,
        }
    }

    impl Host for Mock {
        fn dev(&mut self) -> bool {
            self.dev
        }

        fn player_name(&mut self) -> String {
            self.name.clone()
        }

        fn plugin_dir(&mut self) -> String {
            self.dir.clone()
        }

        fn enter_lock_door(&mut self) -> bool {
            self.lock
        }

        fn set_enter_lock_door(&mut self, on: bool) {
            self.lock = on;
            self.calls.push(format!("lock {}", i32::from(on)));
        }

        fn passenger_stay(&mut self) -> bool {
            self.stay
        }

        fn set_passenger_stay(&mut self, on: bool) {
            self.stay = on;
            self.calls.push(format!("stay {}", i32::from(on)));
        }

        fn phone_off(&mut self) -> bool {
            self.phone
        }

        fn set_phone_off(&mut self, on: bool) {
            self.phone = on;
            self.calls.push(format!("phone {}", i32::from(on)));
        }

        fn guard_mode(&mut self) -> i32 {
            self.guard
        }

        fn set_guard_mode(&mut self, mode: i32) {
            self.guard = mode;
            self.calls.push(format!("guard {}", mode));
        }

        fn copy_mode(&mut self) -> i32 {
            self.copy
        }

        fn set_copy_mode(&mut self, mode: i32) {
            self.copy = mode;
            self.calls.push(format!("copy {}", mode));
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn file_size(&mut self, path: &str) -> Option<u64> {
            self.file_size_paths.push(path.to_string());
            if self.file_present {
                Some(self.file.len() as u64)
            } else {
                None
            }
        }

        fn read_file_from(&mut self, path: &str, from: u64) -> Vec<u8> {
            self.file_reads.push((path.to_string(), from));
            let from = from as usize;
            if from >= self.file.len() {
                Vec::new()
            } else {
                self.file[from..].to_vec()
            }
        }

        fn ped_valid(&mut self, _me: u64) -> bool {
            self.ped_valid
        }

        fn ped_in_any_vehicle(&mut self, _me: u64) -> bool {
            self.in_any_vehicle
        }

        fn clear_ped_tasks_immediately(&mut self, me: u64) {
            self.calls.push(format!("clear_tasks {}", me));
        }

        fn set_entity_coords_no_offset(&mut self, me: u64, at: [f32; 3]) {
            self.calls.push(format!(
                "coords {} {:.4} {:.4} {:.4}",
                me, at[0], at[1], at[2]
            ));
        }

        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.coords.get(&entity).copied().unwrap_or([0.0, 0.0, 0.0])
        }

        fn entity_heading(&mut self, entity: u64) -> f32 {
            self.headings.get(&entity).copied().unwrap_or(0.0)
        }

        fn entity_exists(&mut self, entity: u64) -> bool {
            self.exists.contains(&entity)
        }

        fn entity_speed(&mut self, entity: u64) -> f32 {
            self.speeds.get(&entity).copied().unwrap_or(0.0)
        }

        fn remotes(&mut self) -> Vec<Remote> {
            self.remotes.clone()
        }

        fn passenger_driver_other(&mut self, v: u64) -> bool {
            self.driver_other.contains(&v)
        }

        fn ped_in_seat(&mut self, v: u64, seat: i32) -> u64 {
            self.seats.get(&(v, seat)).copied().unwrap_or(0)
        }

        fn ped_in_vehicle(&mut self, ped: u64, v: u64) -> bool {
            self.in_vehicle.contains(&(ped, v))
        }

        fn passenger_car(&mut self) -> u64 {
            self.passenger_car
        }

        fn passenger_seat(&mut self) -> i32 {
            self.passenger_seat
        }

        fn passenger_pend_car(&mut self) -> u64 {
            self.passenger_pend_car
        }

        fn passenger_jack_stops(&mut self) -> i32 {
            self.passenger_jack_stops
        }

        fn passenger_reset(&mut self) {
            self.calls.push("passenger_reset".to_string());
            self.passenger_car = 0;
            self.passenger_seat = -3;
            self.passenger_pend_car = 0;
        }

        fn passenger_enter_nearest(&mut self, me: u64, now: u64, o: &EnterOpts) -> bool {
            self.calls.push(format!(
                "enter_nearest {} {} warp={} flags={} speed={:.2} timeout={} wait_driver={} warp_above={:.2}",
                me,
                now,
                i32::from(o.warp),
                o.flags,
                o.speed,
                o.timeout_ms,
                i32::from(o.wait_driver),
                o.warp_above
            ));
            if self.enter_ok {
                self.passenger_car = self.enter_car;
                self.passenger_seat = self.enter_seat;
            }
            self.enter_ok
        }

        fn guarded_entering(&mut self, _me: u64) -> (u64, i32) {
            self.entering
        }

        fn script_task_status(&mut self, _me: u64, _hash: u32) -> i32 {
            self.task_status
        }

        fn vehicle_door_open(&mut self, v: u64, door: i32) -> bool {
            self.doors.get(&(v, door)).copied().unwrap_or(false)
        }

        fn vehicle_for(&mut self, net: u16) -> u64 {
            self.vehicle_for_map.get(&net).copied().unwrap_or(0)
        }

        fn relationship(&mut self, me: u64, copy: u64) -> i32 {
            self.rel_calls.push((me, copy));
            self.rel.get(&copy).copied().unwrap_or(0)
        }

        fn ped_being_jacked(&mut self, ped: u64) -> bool {
            self.being_jacked.contains(&ped)
        }

        fn ped_jacking(&mut self, _me: u64) -> bool {
            self.jacking_calls += 1;
            self.jacking
        }

        fn control_normal(&mut self, _group: i32, action: u32) -> f32 {
            self.control_queries += 1;
            self.controls.get(&action).copied().unwrap_or(0.0)
        }

        fn task_active(&mut self, _me: u64, task: i32) -> bool {
            self.task_queries += 1;
            self.active_tasks.contains(&task)
        }

        fn enter_stop(&mut self) -> Option<(String, u64)> {
            self.enter_stop.clone()
        }

        fn intruder_text(&mut self, _now: u64) -> String {
            self.intruder.clone()
        }
    }

    #[test]
    fn parse_matches_cpp_defaults_and_keys() {
        let r = parse("");
        assert_eq!(r.name, "unnamed");
        assert_eq!(r.n, 10);
        assert_eq!(r.o, EnterOpts::default());
        assert!(r.lock && r.stay && r.phone);
        assert_eq!(r.guard, 7);
        assert_eq!(r.copy, 8);
        assert_eq!(r.hold_ms, 10000);

        let r = parse("  paxtest name=warp  n=0 warp=1 flags=-3 speed=2.5 timeout=250 wait_driver=1 lock=0 stay=0 phone=0 guard=15 hold=99999 copy=0 warp_above=0.25 unknown=9 bare =x");
        assert_eq!(r.name, "warp");
        assert_eq!(r.n, 1);
        assert!(r.o.warp);
        assert_eq!(r.o.flags, -3);
        assert_eq!(r.o.speed, 2.5);
        assert_eq!(r.o.timeout_ms, 250);
        assert!(r.o.wait_driver);
        assert!(!r.lock && !r.stay && !r.phone);
        assert_eq!(r.guard, 15);
        assert_eq!(r.hold_ms, 60000);
        assert_eq!(r.copy, 0);
        assert_eq!(r.o.warp_above, 0.25);

        let r = parse("n=999 hold=5 warp=0 lock=1 stay=x phone=yes copy=-2 timeout=1e3 speed=1e-1 warp_above=abc name=hold name=x=y");
        assert_eq!(r.name, "x=y");
        assert_eq!(r.n, 100);
        assert_eq!(r.hold_ms, 1000);
        assert!(!r.o.warp);
        assert!(r.lock && r.stay && r.phone);
        assert_eq!(r.copy, -2);
        assert_eq!(r.o.timeout_ms, 1);
        assert_eq!(r.o.speed, 0.1);
        assert_eq!(r.o.warp_above, 0.0);

        let r = parse("n=-5 guard=-1 speed=.5 timeout=-7 hold=1000 warp_above=1. voice=x");
        assert_eq!(r.n, 1);
        assert_eq!(r.guard, -1);
        assert_eq!(r.o.speed, 0.5);
        assert_eq!(r.o.timeout_ms, -7);
        assert_eq!(r.hold_ms, 1000);
        assert_eq!(r.o.warp_above, 1.0);
        assert_eq!(r.name, "unnamed");

        let r = parse("name= speed=1. unknown=");
        assert_eq!(r.name, "unnamed");
        assert_eq!(r.o.speed, 1.0);
    }

    #[test]
    fn read_file_reads_lines_incrementally_with_bom_and_goto() {
        let mut c = Paxtest::new();
        let mut m = Mock::new();
        m.name = "Player One!".to_string();
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(b"paxtest name=a n=0\r\n");
        bytes.extend_from_slice(b"junk line\n");
        bytes.extend_from_slice(b"paxgoto 1.5 -2.5 3\n");
        bytes.extend_from_slice(b"paxgoto 1 2\n");
        bytes.extend_from_slice(b"\xEF\xBB\xBFpaxgoto 4 5 6\n");
        bytes.extend_from_slice(b"paxtest name=b hold=5   \n");
        bytes.extend_from_slice(b"paxgoto 7 8\npartial");
        m.write_bytes(bytes.clone());
        let path = "C:\\vimp\\vimp-paxtest-PlayerOne.txt".to_string();
        c.read_file(&mut m, 0);
        assert_eq!(m.file_size_paths, vec![path.clone()]);
        assert_eq!(m.file_reads, vec![(path.clone(), 0)]);
        assert_eq!(
            m.logs,
            vec![
                "paxtest: reading vimp-paxtest-PlayerOne.txt".to_string(),
                "paxtest: queued: paxtest name=a n=0".to_string(),
                "paxtest: queued: paxgoto 1.5 -2.5 3".to_string(),
                "paxtest: queued: paxgoto 1 2".to_string(),
                "paxtest: queued: paxgoto 4 5 6".to_string(),
                "paxtest: queued: paxtest name=b hold=5".to_string(),
                "paxtest: queued: paxgoto 7 8".to_string(),
            ]
        );
        assert_eq!(c.goto_at, [7.0, 8.0, 6.0]);
        assert!(c.goto_on);
        let tail = b"partial".len() as u64;
        assert_eq!(c.read_pos, bytes.len() as u64 - tail);
        assert_eq!(c.queue.len(), 2);
        let a = c.queue.pop_front().unwrap();
        assert_eq!(a.name, "a");
        assert_eq!(a.n, 1);
        let b = c.queue.pop_front().unwrap();
        assert_eq!(b.name, "b");
        assert_eq!(b.hold_ms, 1000);

        m.logs.clear();
        c.read_file(&mut m, 499);
        assert_eq!(m.file_size_paths.len(), 1);
        assert!(m.logs.is_empty());

        let from = c.read_pos;
        let mut grown = bytes.clone();
        grown.extend_from_slice(b" done\n");
        m.write_bytes(grown.clone());
        c.read_file(&mut m, 500);
        assert_eq!(m.file_size_paths.len(), 2);
        assert_eq!(m.file_reads.last().unwrap(), &(path.clone(), from));
        assert_eq!(c.read_pos, grown.len() as u64);
        assert!(m.logs.is_empty());

        let mut shrunk = b"paxtest name=small\n".to_vec();
        shrunk.extend_from_slice(b"paxtest name=second\n");
        m.write_bytes(shrunk.clone());
        c.read_file(&mut m, 1000);
        assert_eq!(m.file_reads.last().unwrap(), &(path.clone(), 0));
        assert_eq!(
            m.logs,
            vec![
                "paxtest: queued: paxtest name=small".to_string(),
                "paxtest: queued: paxtest name=second".to_string(),
            ]
        );
        assert_eq!(c.read_pos, shrunk.len() as u64);
        assert_eq!(c.queue.len(), 2);
        assert_eq!(c.queue.pop_front().unwrap().name, "small");
        assert_eq!(c.queue.pop_front().unwrap().name, "second");
    }

    #[test]
    fn read_file_missing_empty_and_sanitized_names() {
        let mut c = Paxtest::new();
        let mut m = Mock::new();
        m.name = "!!!".to_string();
        c.read_file(&mut m, 0);
        assert_eq!(
            m.file_size_paths,
            vec!["C:\\vimp\\vimp-paxtest.txt".to_string()]
        );
        assert!(!c.said);
        assert!(m.logs.is_empty());
        assert!(m.file_reads.is_empty());

        c.read_file(&mut m, 1);
        assert_eq!(m.file_size_paths.len(), 1);

        m.write_file("");
        c.read_file(&mut m, 500);
        assert!(c.said);
        assert_eq!(m.logs, vec!["paxtest: reading vimp-paxtest.txt".to_string()]);
        assert!(m.file_reads.is_empty());

        m.logs.clear();
        m.write_file("paxtestx name=prefixed\n");
        c.read_file(&mut m, 1000);
        assert_eq!(m.logs, vec!["paxtest: queued: paxtestx name=prefixed".to_string()]);
        assert_eq!(m.file_reads.len(), 1);
        assert_eq!(c.queue.len(), 1);
        let r = c.queue.pop_front().unwrap();
        assert_eq!(r.name, "prefixed");
        assert_eq!(r.n, 10);
        assert_eq!(m.logs.len(), 1);
    }

    #[test]
    fn read_file_goto_needs_three_floats_and_accepts_extra_spaces() {
        let mut c = Paxtest::new();
        let mut m = Mock::new();
        m.write_file("paxgoto 1 2\n");
        c.read_file(&mut m, 0);
        assert_eq!(c.goto_at, [1.0, 2.0, 0.0]);
        assert!(!c.goto_on);
        assert_eq!(
            m.logs,
            vec![
                "paxtest: reading vimp-paxtest-tester.txt".to_string(),
                "paxtest: queued: paxgoto 1 2".to_string(),
            ]
        );

        m.logs.clear();
        let mut text = b"paxgoto 1 2\n".to_vec();
        text.extend_from_slice(b"paxgoto  7  8  9 junk\n");
        m.write_bytes(text.clone());
        c.read_file(&mut m, 500);
        assert_eq!(c.goto_at, [7.0, 8.0, 9.0]);
        assert!(c.goto_on);
        assert_eq!(
            m.logs,
            vec!["paxtest: queued: paxgoto  7  8  9 junk".to_string()]
        );

        m.logs.clear();
        let mut text2 = text.clone();
        text2.extend_from_slice(b"paxgoto .5 -.25 1e1\npaxgoto 3 abc 4\npaxgoto \n");
        m.write_bytes(text2);
        c.read_file(&mut m, 1000);
        assert_eq!(c.goto_at, [3.0, -0.25, 10.0]);
        assert!(c.goto_on);
        assert_eq!(m.logs.len(), 2);

        let mut c = Paxtest::new();
        let mut m = Mock::new();
        m.write_file("paxgoto 1 2 3\n");
        m.name = "a-b_c9".to_string();
        c.read_file(&mut m, 0);
        assert_eq!(c.goto_at, [1.0, 2.0, 3.0]);
        assert!(c.goto_on);
        assert_eq!(
            m.file_size_paths,
            vec!["C:\\vimp\\vimp-paxtest-a-b_c9.txt".to_string()]
        );

        let mut c = Paxtest::new();
        let mut m = Mock::new();
        m.write_file("paxgoto 1 2\n");
        c.read_file(&mut m, 0);
        assert_eq!(c.goto_at, [1.0, 2.0, 0.0]);
        assert!(!c.goto_on);
        let mut text = b"paxgoto 1 2\n".to_vec();
        text.extend_from_slice(b"paxgoto 9 8\n");
        m.write_bytes(text);
        c.read_file(&mut m, 500);
        assert_eq!(c.goto_at, [9.0, 8.0, 0.0]);
        assert!(!c.goto_on);
    }

    #[test]
    fn player_car_and_my_seat_rules() {
        let mut m = Mock::new();
        m.coords.insert(ME, [0.0, 0.0, 0.0]);
        m.remotes = vec![
            Remote {
                net: 1,
                kind: K_ENTITY_PLAYER,
                spawned: true,
                ped: 0x11,
                veh_net: 0,
                seat: 0,
            },
            Remote {
                net: 2,
                kind: K_ENTITY_VEHICLE,
                spawned: false,
                ped: 0x12,
                veh_net: 0,
                seat: 0,
            },
            remote_vehicle(3, 0x101),
            remote_vehicle(4, 0x103),
            remote_vehicle(5, 0x104),
            remote_vehicle(0xFF00, 0x105),
            remote_vehicle(6, 0x106),
            remote_vehicle(7, 0x102),
        ];
        m.add_car(0x101, [3.0, 4.0, 0.0], true);
        m.add_car(0x102, [1.0, 1.0, 100.0], true);
        m.add_car(0x103, [0.0, 0.0, 0.0], false);
        m.add_car(0x104, [0.0, 0.0, 0.0], true);
        m.driver_other.remove(&0x104);
        m.add_car(0x106, [40000.0, 0.0, 0.0], true);
        m.add_car(0x105, [0.0, 0.0, 0.0], true);
        assert_eq!(Paxtest::player_car(&mut m, ME), 0x102);

        let mut tie = Mock::new();
        tie.coords.insert(ME, [0.0, 0.0, 0.0]);
        tie.remotes = vec![remote_vehicle(9, 0x209), remote_vehicle(4, 0x204)];
        tie.add_car(0x209, [5.0, 0.0, 0.0], true);
        tie.add_car(0x204, [5.0, 0.0, 0.0], true);
        assert_eq!(Paxtest::player_car(&mut tie, ME), 0x204);

        let mut empty = Mock::new();
        assert_eq!(Paxtest::player_car(&mut empty, ME), 0);

        let mut seats = Mock::new();
        let v = 0x700;
        assert_eq!(Paxtest::my_seat(&mut seats, ME, v), -3);
        seats.seats.insert((v, -1), ME);
        assert_eq!(Paxtest::my_seat(&mut seats, ME, v), -1);
        seats.seats.insert((v, 7), 0x2222);
        assert_eq!(Paxtest::my_seat(&mut seats, 0x2222, v), 7);
        seats.seats.insert((v, 8), 0x3333);
        assert_eq!(Paxtest::my_seat(&mut seats, 0x3333, v), -3);
        seats.seats.insert((v, 0), 0x4444);
        assert_eq!(Paxtest::my_seat(&mut seats, 0x4444, v), 0);
    }

    #[test]
    fn step_requires_dev_and_valid_ped() {
        let mut c = Paxtest::new();
        c.queue.push_back(parse("paxtest name=x"));
        let mut m = Mock::new();
        m.write_file("paxtest name=file\n");
        m.dev = false;
        c.step(&mut m, ME, 0);
        assert!(!c.on);
        assert_eq!(c.queue.len(), 1);
        assert!(m.logs.is_empty());
        assert!(m.file_size_paths.is_empty());
        m.dev = true;
        m.ped_valid = false;
        c.step(&mut m, ME, 0);
        assert!(!c.on);
        assert_eq!(c.queue.len(), 1);
        assert!(m.logs.is_empty());
        assert!(m.file_size_paths.is_empty());
        m.ped_valid = true;
        c.step(&mut m, ME, 0);
        assert!(c.on);
        assert_eq!(c.run.name, "x");
        assert_eq!(c.queue.len(), 1);
        assert_eq!(c.phase, 0);
        assert_eq!(c.at, 1000);
        assert_eq!(m.logs.len(), 4);
        assert_eq!(m.logs[0], "paxtest: reading vimp-paxtest-tester.txt");
        assert_eq!(m.logs[1], "paxtest: queued: paxtest name=file");
        assert!(m.logs[2].starts_with("paxtest: x: copy 8 warp_above 1.0"));
        assert_eq!(m.logs[3], "paxtest: x: guard 7, 10 tries, walk flags 1 speed 1.0 timeout 10000 wait_driver 0 lock 1 stay 1 phone 1");
    }

    #[test]
    fn step_goto_moves_only_when_idle_and_logs() {
        let mut c = Paxtest::new();
        c.goto_on = true;
        c.goto_at = [1.5, 2.5, 3.5];
        let mut m = Mock::new();
        m.in_any_vehicle = true;
        c.step(&mut m, ME, 0);
        assert!(!c.goto_on);
        assert!(!c.on);
        assert_eq!(
            m.calls,
            vec![
                format!("clear_tasks {}", ME),
                format!("coords {} 1.5000 2.5000 3.5000", ME),
            ]
        );
        assert_eq!(m.logs, vec!["paxtest: moved to 1.5 2.5 3.5".to_string()]);

        let mut c = Paxtest::new();
        c.goto_on = true;
        c.goto_at = [-10.0, 0.0, 4.0];
        let mut m = Mock::new();
        c.step(&mut m, ME, 0);
        assert_eq!(
            m.calls,
            vec![format!("coords {} -10.0000 0.0000 4.0000", ME)]
        );
        assert_eq!(m.logs, vec!["paxtest: moved to -10.0 0.0 4.0".to_string()]);

        let mut c = Paxtest::new();
        c.on = true;
        c.at = 10;
        c.goto_on = true;
        c.goto_at = [9.0, 9.0, 9.0];
        let mut m = Mock::new();
        c.step(&mut m, ME, 0);
        assert!(c.goto_on);
        assert!(m.calls.is_empty());
        assert!(m.logs.is_empty());
    }

    #[test]
    fn step_phase_zero_teleports_beside_car_and_waits() {
        let mut c = Paxtest::new();
        let mut m = Mock::new();
        m.coords.insert(ME, [0.0, 0.0, 0.0]);
        c.queue.push_back(parse("paxtest name=p0 n=1"));
        c.step(&mut m, ME, 0);
        assert!(c.on);
        assert_eq!(c.phase, 0);
        assert_eq!(c.at, 1000);
        assert_eq!(m.logs.len(), 2);
        assert!(m.logs[0].starts_with("paxtest: p0: copy 8 warp_above 1.0"));
        assert_eq!(m.logs[1], "paxtest: p0: guard 7, 1 tries, walk flags 1 speed 1.0 timeout 10000 wait_driver 0 lock 1 stay 1 phone 1");
        c.step(&mut m, ME, 999);
        assert_eq!(c.at, 1000);
        assert_eq!(m.logs.len(), 2);
        c.step(&mut m, ME, 1000);
        assert_eq!(c.at, 2000);
        assert_eq!(m.logs.len(), 2);
        c.step(&mut m, ME, 10001);
        assert_eq!(c.at, 11001);
        assert_eq!(c.no_car_said, 10001);
        assert_eq!(m.logs.len(), 3);
        assert_eq!(
            m.logs[2],
            "paxtest: no car driven by a player in sight; waiting"
        );
        c.step(&mut m, ME, 10500);
        assert_eq!(c.at, 11001);
        m.remotes = vec![remote_vehicle(7, 0x6000)];
        m.add_car(0x6000, [10.0, 20.0, 5.0], true);
        m.headings.insert(0x6000, 0.0);
        c.step(&mut m, ME, 11001);
        assert_eq!(c.car, 0x6000);
        assert_eq!(c.phase, 1);
        assert_eq!(c.at, 13501);
        assert_eq!(
            m.calls,
            vec![
                "guard 7".to_string(),
                "copy 8".to_string(),
                "lock 1".to_string(),
                "stay 1".to_string(),
                "phone 1".to_string(),
                format!("coords {} 13.0000 20.0000 5.5000", ME),
            ]
        );
        assert_eq!(m.logs.len(), 3);
        c.step(&mut m, ME, 12000);
        assert_eq!(m.calls.len(), 6);

        let mut c = Paxtest::new();
        c.queue.push_back(parse("paxtest name=h"));
        let mut m = Mock::new();
        m.coords.insert(ME, [0.0, 0.0, 0.0]);
        m.remotes = vec![remote_vehicle(3, 0x6001)];
        m.add_car(0x6001, [10.0, 20.0, 5.0], true);
        m.headings.insert(0x6001, 90.0);
        m.in_any_vehicle = true;
        m.passenger_car = 0x777;
        m.passenger_seat = 2;
        m.passenger_pend_car = 0x777;
        c.step(&mut m, ME, 0);
        assert_eq!(
            m.calls,
            vec![
                "guard 7".to_string(),
                "copy 8".to_string(),
                "lock 1".to_string(),
                "stay 1".to_string(),
                "phone 1".to_string(),
                format!("clear_tasks {}", ME),
                "passenger_reset".to_string(),
                format!("coords {} 10.0000 23.0000 5.5000", ME),
            ]
        );
        assert_eq!(m.passenger_car, 0);
        assert_eq!(m.passenger_seat, -3);
        assert_eq!(m.passenger_pend_car, 0);
        assert_eq!(c.car, 0x6001);

        let mut c = Paxtest::new();
        c.queue.push_back(parse("paxtest name=h2"));
        let mut m = Mock::new();
        m.coords.insert(ME, [0.0, 0.0, 0.0]);
        m.remotes = vec![remote_vehicle(3, 0x6002)];
        m.add_car(0x6002, [0.0, 0.0, 0.0], true);
        m.passenger_car = 0x888;
        c.step(&mut m, ME, 0);
        assert_eq!(
            m.calls,
            vec![
                "guard 7".to_string(),
                "copy 8".to_string(),
                "lock 1".to_string(),
                "stay 1".to_string(),
                "phone 1".to_string(),
                format!("clear_tasks {}", ME),
                "passenger_reset".to_string(),
                format!("coords {} 3.0000 0.0000 0.5000", ME),
            ]
        );
    }

    #[test]
    fn step_phase_one_enter_nearest_nocar_and_success() {
        let mut c = Paxtest::new();
        c.on = true;
        c.phase = 1;
        c.run = parse("paxtest name=enter n=2 warp=1 flags=2 speed=1.5 timeout=300 wait_driver=1 lock=0 stay=0 phone=0 guard=3 copy=4 hold=5000 warp_above=2.0");
        c.car = 0x111;
        c.seated_at = 77;
        c.wheel_at = 88;
        c.was_in = true;
        c.saw_entering = true;
        c.max_speed = 9.0;
        c.last_task = 3;
        c.still_since = 44;
        c.trace_was = "old".to_string();
        c.jack_since = 55;
        c.jack_seen = 6;
        c.wheel_lost_at = 66;
        c.at = 0;
        let mut m = Mock::new();
        m.intruder = "none seen yet".to_string();
        c.step(&mut m, ME, 1000);
        assert_eq!(
            m.calls,
            vec![format!(
                "enter_nearest {} 1000 warp=1 flags=2 speed=1.50 timeout=300 wait_driver=1 warp_above=2.00",
                ME
            )]
        );
        assert_eq!(
            m.logs,
            vec![
                "paxtest: enter #1 NOCAR after 0 ms: enterNearest found no seat | enter task -1, entering seen 0, our max speed 0.0 m/s | car speed -1.0 m/s, driver's copy seated -1, our code: nothing | scripts: none seen yet".to_string()
            ]
        );
        assert_eq!(c.k, 1);
        assert_eq!(c.phase, 0);
        assert_eq!(c.at, 2000);
        assert_eq!(c.fired, 1000);
        assert_eq!(c.seated_at, 0);
        assert_eq!(c.wheel_at, 0);
        assert!(!c.was_in);
        assert!(!c.saw_entering);
        assert_eq!(c.max_speed, 0.0);
        assert_eq!(c.last_task, -1);
        assert_eq!(c.still_since, 0);
        assert!(c.trace_was.is_empty());
        assert_eq!(c.jack_since, 0);
        assert_eq!(c.jack_seen, 0);
        assert_eq!(c.wheel_lost_at, 0);

        let mut c = Paxtest::new();
        c.on = true;
        c.phase = 1;
        c.run = parse("paxtest name=okrun warp=1 flags=2 speed=1.5 timeout=300 wait_driver=1 warp_above=2.0");
        c.at = 0;
        let mut m = Mock::new();
        m.enter_ok = true;
        m.enter_car = 0x777;
        m.enter_seat = 2;
        c.step(&mut m, ME, 100);
        assert!(m.logs.is_empty());
        assert_eq!(c.car, 0x777);
        assert_eq!(c.seat, 2);
        assert_eq!(c.phase, 2);
        assert_eq!(c.fired, 100);
        assert_eq!(c.k, 0);
        assert_eq!(
            m.calls,
            vec![format!(
                "enter_nearest {} 100 warp=1 flags=2 speed=1.50 timeout=300 wait_driver=1 warp_above=2.00",
                ME
            )]
        );
    }

    #[test]
    fn step_watch_trace_controls_tasks_and_who() {
        let (mut c, mut m) = watching("paxtest name=watch warp=1");
        m.speeds.insert(ME, 0.2);
        m.controls.insert(joaat_str("INPUT_VEH_SHUFFLE"), 0.5);
        m.controls.insert(joaat_str("INPUT_ENTER"), 0.0);
        m.controls.insert(joaat_str("INPUT_SPRINT"), 1.0);
        m.active_tasks.extend([0, 42, 699]);
        c.step(&mut m, ME, 1200);
        assert_eq!(
            c.trace_was,
            "wheel none, rel -1, copy in car -1 being jacked -1 | us seat -3 jacking 0 entering 0 | doors open 0 0"
        );
        assert_eq!(
            m.logs,
            vec!["paxtest: watch #1 +200 ms: wheel none, rel -1, copy in car -1 being jacked -1 | us seat -3 jacking 0 entering 0 | doors open 0 0 | our tasks: 0 42 699 | controls: VEH_SHUFFLE=0.50 SPRINT=1.00".to_string()]
        );
        assert_eq!(m.task_queries, 700);
        assert_eq!(m.control_queries, 10);
        assert_eq!(m.jacking_calls, 1);
        assert_eq!(c.last_task, 7);
        assert_eq!(c.still_since, 1200);
        assert_eq!(c.max_speed, 0.2);
        assert!(!c.saw_entering);
        assert!(!c.was_in);

        c.step(&mut m, ME, 1300);
        assert_eq!(m.logs.len(), 1);
        assert_eq!(m.task_queries, 700);
        assert_eq!(m.control_queries, 10);
        assert_eq!(m.jacking_calls, 2);
        assert_eq!(c.still_since, 1200);

        m.remotes = vec![
            remote_player(9, COPY, 7, -1),
            remote_player(3, OTHER, 7, -1),
            remote_player(5, 0x555, 7, 0),
            Remote {
                net: 6,
                kind: K_ENTITY_PLAYER,
                spawned: false,
                ped: 0x666,
                veh_net: 7,
                seat: -1,
            },
            remote_player(4, 0x444, 8, -1),
            remote_player(0, 0x111, 0, -1),
            remote_vehicle(8, 0x888),
        ];
        m.vehicle_for_map.insert(7, CAR);
        m.vehicle_for_map.insert(8, 0xDEAD);
        m.rel.insert(COPY, 55);
        m.rel.insert(OTHER, 66);
        m.seats.insert((CAR, -1), COPY);
        m.in_vehicle.insert((COPY, CAR));
        m.being_jacked.insert(COPY);
        m.doors.insert((CAR, 0), true);
        m.entering = (CAR, 1);
        m.jacking = true;
        m.controls.clear();
        m.active_tasks.clear();
        c.step(&mut m, ME, 1400);
        assert_eq!(
            m.logs.last().unwrap(),
            "paxtest: watch #1 +400 ms: wheel copy, rel 55, copy in car 1 being jacked 1 | us seat -3 jacking 1 entering 1 | doors open 1 0 | our tasks: | controls: none"
        );
        assert_eq!(m.rel_calls, vec![(ME, COPY)]);
        assert_eq!(m.task_queries, 1400);
        assert_eq!(m.control_queries, 20);
        assert_eq!(m.jacking_calls, 3);
        assert!(c.saw_entering);
        assert_eq!(c.jack_seen, 0);
        assert_eq!(c.jack_since, 0);
        assert_eq!(c.last_task, 7);
        assert_eq!(c.max_speed, 0.2);

        m.seats.insert((CAR, -1), OTHER);
        c.step(&mut m, ME, 1500);
        assert!(m.logs.last().unwrap().contains("wheel other, rel 55"));
        assert_eq!(m.rel_calls.len(), 2);
        assert_eq!(m.task_queries, 2100);
        assert_eq!(m.control_queries, 30);

        m.seats.insert((CAR, -1), ME);
        c.step(&mut m, ME, 1600);
        assert!(m.logs.last().unwrap().contains("wheel us, rel 55"));
        assert_eq!(m.logs.len(), 4);
        assert_eq!(m.task_queries, 2800);
        assert_eq!(m.control_queries, 40);
        assert_eq!(m.jacking_calls, 5);
    }

    #[test]
    fn step_watch_pulled_when_copy_leaves_wheel() {
        let (mut c, mut m) = watching("paxtest name=pull warp=1 n=2");
        m.speeds.insert(CAR, 3.2);
        m.in_vehicle.insert((ME, CAR));
        m.seats.insert((CAR, 1), ME);
        c.trace_was = "wheel none, rel -1, copy in car -1 being jacked -1 | us seat 1 jacking 0 entering 0 | doors open 0 0".to_string();
        c.step(&mut m, ME, 1000);
        assert_eq!(c.wheel_lost_at, 1000);
        assert_eq!(c.seated_at, 1000);
        assert!(c.was_in);
        assert_eq!(c.k, 0);
        assert!(m.logs.is_empty());
        c.step(&mut m, ME, 1999);
        assert_eq!(c.k, 0);
        assert_eq!(c.wheel_lost_at, 1000);
        assert_eq!(c.seated_at, 1000);
        c.step(&mut m, ME, 2000);
        assert_eq!(c.k, 1);
        assert_eq!(c.phase, 0);
        assert_eq!(c.at, 3000);
        assert_eq!(c.tally.get("PULLED"), Some(&1));
        assert_eq!(
            m.logs,
            vec!["paxtest: pull #1 PULLED after 1000 ms: the driver's copy off the wheel 1 s while we sit | enter task 7, entering seen 0, our max speed 0.0 m/s | car speed 3.2 m/s, driver's copy seated 0, our code: nothing | scripts: ".to_string()]
        );
    }

    #[test]
    fn step_watch_jacking_counts_restarts() {
        let (mut c, mut m) = watching("paxtest name=jack warp=1");
        m.in_vehicle.insert((ME, CAR));
        m.seats.insert((CAR, 1), ME);
        m.jacking = true;
        c.step(&mut m, ME, 1100);
        assert_eq!(c.jack_seen, 1);
        assert_eq!(c.jack_since, 1100);
        m.jacking = false;
        c.step(&mut m, ME, 1150);
        assert_eq!(c.jack_seen, 1);
        assert_eq!(c.jack_since, 0);
        m.jacking = true;
        c.step(&mut m, ME, 1200);
        assert_eq!(c.jack_seen, 2);
        assert_eq!(c.jack_since, 1200);
        assert_eq!(c.k, 0);
        assert_eq!(c.seated_at, 1100);
    }

    #[test]
    fn step_watch_wheel_when_seat_is_driver_with_copy_trace() {
        let mut c = Paxtest::new();
        c.on = true;
        c.phase = 2;
        c.run = parse("paxtest name=wheel n=1 warp=1");
        c.car = CAR;
        c.seat = 1;
        c.fired = 500;
        c.k = 0;
        c.at = 0;
        let mut m = Mock::new();
        m.exists.insert(CAR);
        m.speeds.insert(CAR, 1.5);
        m.in_vehicle.insert((ME, CAR));
        m.seats.insert((CAR, -1), ME);
        m.remotes = vec![remote_player(2, ME, 5, -1)];
        m.vehicle_for_map.insert(5, CAR);
        c.step(&mut m, ME, 1000);
        assert_eq!(
            c.trace_was,
            "wheel copy, rel 0, copy in car 1 being jacked 0 | us seat -1 jacking 0 entering 0 | doors open 0 0"
        );
        assert_eq!(c.wheel_at, 1000);
        assert_eq!(c.seated_at, 0);
        assert_eq!(c.k, 0);
        assert_eq!(m.logs.len(), 1);
        c.step(&mut m, ME, 2499);
        assert_eq!(c.wheel_at, 1000);
        assert_eq!(c.k, 0);
        assert_eq!(m.logs.len(), 1);
        c.step(&mut m, ME, 2500);
        assert_eq!(c.k, 1);
        assert_eq!(c.phase, 0);
        assert_eq!(c.at, 3500);
        assert_eq!(m.logs.len(), 3);
        assert_eq!(
            m.logs[1],
            "paxtest: wheel #1 WHEEL after 2000 ms: at the wheel 1.5 s (asked seat 1) | enter task 7, entering seen 0, our max speed 0.0 m/s | car speed 1.5 m/s, driver's copy seated 1, our code: nothing | scripts: "
        );
        assert_eq!(m.logs[2], "paxtest: wheel done 0/1 (WHEEL 1)");
    }

    #[test]
    fn step_watch_copy_at_wheel_clears_lost_timer_and_allows_ok() {
        let mut c = Paxtest::new();
        c.on = true;
        c.phase = 2;
        c.run = parse("paxtest name=copyok n=1 warp=1 hold=2000");
        c.car = CAR;
        c.seat = 1;
        c.fired = 500;
        c.k = 0;
        c.at = 0;
        c.wheel_lost_at = 400;
        let mut m = Mock::new();
        m.exists.insert(CAR);
        m.speeds.insert(CAR, 2.0);
        m.speeds.insert(ME, 0.0);
        m.seats.insert((CAR, 1), ME);
        m.seats.insert((CAR, -1), COPY);
        m.in_vehicle.insert((ME, CAR));
        m.in_vehicle.insert((COPY, CAR));
        m.being_jacked.insert(COPY);
        m.rel.insert(COPY, 9);
        m.jacking = true;
        m.passenger_jack_stops = 4;
        m.remotes = vec![remote_player(2, COPY, 5, -1)];
        m.vehicle_for_map.insert(5, CAR);
        c.step(&mut m, ME, 1000);
        assert_eq!(c.wheel_lost_at, 0);
        assert_eq!(c.seated_at, 1000);
        assert_eq!(c.jack_seen, 1);
        assert_eq!(c.jack_since, 1000);
        assert_eq!(c.k, 0);
        assert_eq!(m.logs.len(), 1);
        c.step(&mut m, ME, 3000);
        assert_eq!(c.k, 1);
        assert_eq!(c.phase, 0);
        assert_eq!(c.at, 4000);
        assert_eq!(m.logs.len(), 3);
        assert_eq!(
            m.logs[1],
            "paxtest: copyok #1 OK after 2500 ms: in seat 1 2 s, the copy at the wheel (pulls started 1, stopped by the guard 4) | enter task 7, entering seen 0, our max speed 0.0 m/s | car speed 2.0 m/s, driver's copy seated 1, our code: nothing | scripts: "
        );
        assert_eq!(m.logs[2], "paxtest: copyok done 1/1 (OK 1)");
        assert_eq!(
            m.calls,
            vec![
                "lock 1".to_string(),
                "stay 1".to_string(),
                "phone 1".to_string(),
                "guard 7".to_string(),
                "copy 0".to_string(),
            ]
        );
        assert!(!c.on);
    }

    #[test]
    fn step_watch_ok_counts_jacks_and_restores_after_run() {
        let mut c = Paxtest::new();
        let mut m = Mock::new();
        c.queue.push_back(parse("paxtest name=ok n=1 hold=5000 guard=11 copy=3 lock=0 stay=0 phone=0 warp=1"));
        c.start_run(&mut m);
        assert_eq!(c.run.name, "ok");
        assert_eq!(c.run.hold_ms, 5000);
        assert_eq!(c.run.guard, 11);
        assert_eq!(
            m.calls,
            vec![
                "guard 11".to_string(),
                "copy 3".to_string(),
                "lock 0".to_string(),
                "stay 0".to_string(),
                "phone 0".to_string(),
            ]
        );
        assert_eq!(
            m.logs,
            vec![
                "paxtest: ok: copy 3 warp_above 1.0".to_string(),
                "paxtest: ok: guard 11, 1 tries, warp flags 1 speed 1.0 timeout 10000 wait_driver 0 lock 0 stay 0 phone 0".to_string(),
            ]
        );
        assert!(c.on);
        assert!(c.lock_was);
        assert!(c.stay_was);
        assert!(c.phone_was);
        assert_eq!(c.guard_was, 7);
        assert_eq!(c.copy_was, 8);
        c.phase = 2;
        c.car = CAR;
        c.seat = 2;
        c.fired = 100;
        c.k = 0;
        c.at = 0;
        m.logs.clear();
        m.calls.clear();
        m.exists.insert(CAR);
        m.speeds.insert(CAR, 4.5);
        m.speeds.insert(ME, 0.8);
        m.seats.insert((CAR, 2), ME);
        m.seats.insert((CAR, -1), COPY);
        m.in_vehicle.insert((ME, CAR));
        m.in_vehicle.insert((COPY, CAR));
        m.being_jacked.insert(COPY);
        m.rel.insert(COPY, 42);
        m.jacking = true;
        m.passenger_jack_stops = 2;
        m.task_status = 1;
        m.enter_stop = Some(("the guard".to_string(), 100));
        m.intruder = "none seen yet".to_string();
        m.remotes = vec![remote_player(2, COPY, 5, -1)];
        m.vehicle_for_map.insert(5, CAR);
        c.step(&mut m, ME, 200);
        assert_eq!(
            m.logs,
            vec!["paxtest: ok #1 +100 ms: wheel copy, rel 42, copy in car 1 being jacked 1 | us seat 2 jacking 1 entering 0 | doors open 0 0 | our tasks: | controls: none".to_string()]
        );
        assert_eq!(c.jack_seen, 1);
        assert_eq!(c.jack_since, 200);
        assert_eq!(c.seated_at, 200);
        assert!(c.was_in);
        assert_eq!(c.max_speed, 0.8);
        assert_eq!(c.k, 0);
        c.step(&mut m, ME, 5199);
        assert_eq!(c.k, 0);
        assert_eq!(c.jack_seen, 1);
        assert_eq!(c.jack_since, 200);
        assert_eq!(c.seated_at, 200);
        assert_eq!(m.logs.len(), 1);
        c.step(&mut m, ME, 5200);
        assert_eq!(
            m.logs,
            vec![
                "paxtest: ok #1 +100 ms: wheel copy, rel 42, copy in car 1 being jacked 1 | us seat 2 jacking 1 entering 0 | doors open 0 0 | our tasks: | controls: none".to_string(),
                "paxtest: ok #1 OK after 5100 ms: in seat 2 5 s, the copy at the wheel (pulls started 1, stopped by the guard 2) | enter task 1, entering seen 0, our max speed 0.8 m/s | car speed 4.5 m/s, driver's copy seated 1, our code: the guard | scripts: none seen yet".to_string(),
                "paxtest: ok done 1/1 (OK 1)".to_string(),
            ]
        );
        assert_eq!(c.k, 1);
        assert_eq!(c.ok, 1);
        assert_eq!(c.phase, 0);
        assert_eq!(c.at, 6200);
        assert!(!c.on);
        assert_eq!(c.tally.get("OK"), Some(&1));
        assert_eq!(
            m.calls,
            vec![
                "lock 1".to_string(),
                "stay 1".to_string(),
                "phone 1".to_string(),
                "guard 7".to_string(),
                "copy 8".to_string(),
            ]
        );
        assert!(m.lock);
        assert!(m.stay);
        assert!(m.phone);
        assert_eq!(m.guard, 7);
        assert_eq!(m.copy, 8);
    }

    #[test]
    fn step_watch_eject_paths() {
        let (mut c, mut m) = watching("paxtest name=ej warp=1");
        c.fired = 100;
        c.last_task = 5;
        c.saw_entering = true;
        m.exists.clear();
        m.intruder = "no scripts".to_string();
        c.step(&mut m, ME, 500);
        assert_eq!(c.k, 1);
        assert_eq!(c.phase, 0);
        assert_eq!(c.at, 1500);
        assert_eq!(
            m.logs,
            vec!["paxtest: ej #1 EJECT after 400 ms: the car is gone | enter task 5, entering seen 1, our max speed 0.0 m/s | car speed -1.0 m/s, driver's copy seated -1, our code: nothing | scripts: no scripts".to_string()]
        );

        let (mut c, mut m) = watching("paxtest name=ej2 warp=1");
        c.fired = 100;
        c.was_in = true;
        m.entering = (0, -3);
        m.intruder = "none".to_string();
        c.step(&mut m, ME, 500);
        assert_eq!(c.k, 1);
        assert_eq!(m.logs.len(), 2);
        assert!(m.logs[0].starts_with("paxtest: ej2 #1 +400 ms: wheel none"));
        assert_eq!(
            m.logs[1],
            "paxtest: ej2 #1 EJECT after 400 ms: out of the car after sitting in it | enter task 7, entering seen 0, our max speed 0.0 m/s | car speed 0.0 m/s, driver's copy seated 0, our code: nothing | scripts: none"
        );
    }

    #[test]
    fn step_watch_cancel_boundaries_and_guards() {
        let (mut c, mut m) = watching("paxtest name=cancel");
        m.speeds.insert(ME, 0.1);
        c.step(&mut m, ME, 1100);
        assert_eq!(c.still_since, 1100);
        assert_eq!(c.k, 0);
        c.step(&mut m, ME, 1700);
        assert_eq!(c.k, 0);
        assert_eq!(c.still_since, 1100);
        c.step(&mut m, ME, 1701);
        assert_eq!(c.k, 1);
        assert_eq!(c.phase, 0);
        assert_eq!(c.at, 2701);
        assert_eq!(m.logs.len(), 2);
        assert_eq!(
            m.logs[1],
            "paxtest: cancel #1 CANCEL after 701 ms: on foot, not getting in | enter task 7, entering seen 0, our max speed 0.1 m/s | car speed 0.0 m/s, driver's copy seated 0, our code: nothing | scripts: "
        );

        let (mut c, mut m) = watching("paxtest name=w warp=1");
        m.speeds.insert(ME, 0.1);
        c.step(&mut m, ME, 1100);
        c.step(&mut m, ME, 2000);
        assert_eq!(c.k, 0);

        let (mut c, mut m) = watching("paxtest name=t");
        m.speeds.insert(ME, 0.1);
        m.task_status = 1;
        c.step(&mut m, ME, 1100);
        c.step(&mut m, ME, 2000);
        assert_eq!(c.k, 0);

        let (mut c, mut m) = watching("paxtest name=tneg");
        m.speeds.insert(ME, 0.1);
        m.task_status = -1;
        c.step(&mut m, ME, 1100);
        c.step(&mut m, ME, 2000);
        assert_eq!(c.k, 1);
        assert!(m
            .logs
            .last()
            .unwrap()
            .contains("CANCEL after 1000 ms: on foot, not getting in"));

        let (mut c, mut m) = watching("paxtest name=ent");
        m.speeds.insert(ME, 0.1);
        m.entering = (CAR, 1);
        c.step(&mut m, ME, 1100);
        c.step(&mut m, ME, 2000);
        assert_eq!(c.k, 0);
        assert!(c.saw_entering);

        let (mut c, mut m) = watching("paxtest name=wait");
        m.speeds.insert(ME, 0.1);
        m.passenger_pend_car = 0x888;
        c.step(&mut m, ME, 1100);
        c.step(&mut m, ME, 2000);
        assert_eq!(c.k, 0);

        let (mut c, mut m) = watching("paxtest name=move");
        m.speeds.insert(ME, 0.3);
        c.step(&mut m, ME, 1100);
        assert_eq!(c.still_since, 0);
        m.speeds.insert(ME, 0.1);
        c.step(&mut m, ME, 1600);
        assert_eq!(c.still_since, 1600);
        c.step(&mut m, ME, 1701);
        assert_eq!(c.k, 0);
        c.step(&mut m, ME, 2201);
        assert_eq!(c.k, 1);
        assert!(m
            .logs
            .last()
            .unwrap()
            .contains("CANCEL after 1201 ms: on foot, not getting in"));
    }

    #[test]
    fn step_watch_timeout_variants_and_boundaries() {
        let (mut c, mut m) = watching("paxtest name=to timeout=1000 hold=10000 warp=1");
        m.entering = (CAR, 1);
        m.task_status = 1;
        c.step(&mut m, ME, 17000);
        assert_eq!(c.k, 0);
        c.step(&mut m, ME, 17001);
        assert_eq!(c.k, 1);
        assert_eq!(m.logs.len(), 2);
        assert_eq!(
            m.logs[1],
            "paxtest: to #1 TIMEOUT after 16001 ms: still getting in | enter task 1, entering seen 1, our max speed 0.0 m/s | car speed 0.0 m/s, driver's copy seated 0, our code: nothing | scripts: "
        );

        let (mut c, mut m) = watching("paxtest name=in timeout=1000 hold=10000 warp=1");
        m.in_vehicle.insert((ME, CAR));
        m.seats.insert((CAR, 2), ME);
        m.task_status = 1;
        c.trace_was = "wheel none, rel -1, copy in car -1 being jacked -1 | us seat 2 jacking 0 entering 0 | doors open 0 0".to_string();
        c.step(&mut m, ME, 17001);
        assert_eq!(c.k, 1);
        assert_eq!(c.seated_at, 0);
        assert_eq!(m.logs.len(), 1);
        assert_eq!(
            m.logs[0],
            "paxtest: in #1 TIMEOUT after 16001 ms: in seat 2 | enter task 1, entering seen 0, our max speed 0.0 m/s | car speed 0.0 m/s, driver's copy seated 0, our code: nothing | scripts: "
        );

        let (mut c, mut m) = watching("paxtest name=foot timeout=1000 hold=10000 warp=1");
        m.task_status = 1;
        c.trace_was = "wheel none, rel -1, copy in car -1 being jacked -1 | us seat -3 jacking 0 entering 0 | doors open 0 0".to_string();
        c.step(&mut m, ME, 17001);
        assert_eq!(c.k, 1);
        assert_eq!(m.logs.len(), 1);
        assert_eq!(
            m.logs[0],
            "paxtest: foot #1 TIMEOUT after 16001 ms: on foot | enter task 1, entering seen 0, our max speed 0.0 m/s | car speed 0.0 m/s, driver's copy seated 0, our code: nothing | scripts: "
        );

        let (mut c, mut m) = watching("paxtest name=neg timeout=-1000 hold=10000 warp=1");
        m.task_status = 1;
        c.trace_was = "wheel none, rel -1, copy in car -1 being jacked -1 | us seat -3 jacking 0 entering 0 | doors open 0 0".to_string();
        c.step(&mut m, ME, 15000);
        assert_eq!(c.k, 0);
        c.step(&mut m, ME, 15001);
        assert_eq!(c.k, 1);
        assert_eq!(m.logs.len(), 1);
        assert!(m.logs[0].contains("TIMEOUT after 14001 ms: on foot"));
    }

    #[test]
    fn step_starts_next_run_and_empty_queue_idle() {
        let mut c = Paxtest::new();
        c.queue.push_back(parse("paxtest name=r1 n=1 warp=1 lock=0"));
        c.queue.push_back(parse("paxtest name=r2 n=2 warp=1 copy=5"));
        let mut m = Mock::new();
        c.step(&mut m, ME, 0);
        assert_eq!(c.run.name, "r1");
        assert!(c.on);
        assert_eq!(c.phase, 0);
        assert_eq!(c.at, 1000);
        assert_eq!(c.k, 0);
        assert_eq!(c.queue.len(), 1);
        assert!(!m.lock);
        assert_eq!(
            m.calls,
            vec![
                "guard 7".to_string(),
                "copy 8".to_string(),
                "lock 0".to_string(),
                "stay 1".to_string(),
                "phone 1".to_string(),
            ]
        );
        c.phase = 2;
        c.car = 0x99;
        c.fired = 10;
        c.at = 0;
        c.k = 0;
        c.step(&mut m, ME, 100);
        assert!(!c.on);
        assert_eq!(c.k, 1);
        assert_eq!(c.at, 1100);
        assert_eq!(
            m.logs.last().unwrap(),
            "paxtest: r1 done 0/1 (EJECT 1)"
        );
        assert!(m.lock);
        assert_eq!(m.calls.len(), 10);
        assert_eq!(m.calls[5], "lock 1");
        assert_eq!(m.calls[9], "copy 8");

        m.logs.clear();
        m.calls.clear();
        c.step(&mut m, ME, 1200);
        assert!(c.on);
        assert_eq!(c.run.name, "r2");
        assert_eq!(c.k, 0);
        assert_eq!(c.ok, 0);
        assert_eq!(c.phase, 0);
        assert_eq!(c.at, 2200);
        assert!(c.queue.is_empty());
        assert!(c.tally.is_empty());
        assert_eq!(m.copy, 5);
        assert_eq!(
            m.calls,
            vec![
                "guard 7".to_string(),
                "copy 5".to_string(),
                "lock 1".to_string(),
                "stay 1".to_string(),
                "phone 1".to_string(),
            ]
        );
        assert_eq!(m.logs.len(), 2);
        assert_eq!(m.logs[0], "paxtest: r2: copy 5 warp_above 1.0");
        assert_eq!(m.logs[1], "paxtest: r2: guard 7, 2 tries, warp flags 1 speed 1.0 timeout 10000 wait_driver 0 lock 1 stay 1 phone 1");

        c.run.n = 1;
        c.end_try(&mut m, 5000, "TIMEOUT", "on foot");
        assert!(!c.on);
        assert_eq!(c.at, 6000);
        m.logs.clear();
        m.calls.clear();
        c.step(&mut m, ME, 6000);
        assert!(!c.on);
        assert!(c.queue.is_empty());
        assert!(m.logs.is_empty());
        assert!(m.calls.is_empty());
        assert_eq!(c.at, 6000);
    }

    #[test]
    fn end_try_tally_sorting_and_enter_stop_rules() {
        let mut c = Paxtest::new();
        c.run = parse("paxtest name=t n=4 warp=1");
        c.on = true;
        c.lock_was = false;
        c.stay_was = false;
        c.phone_was = false;
        c.guard_was = 9;
        c.copy_was = 2;
        c.fired = 100;
        c.car = 0x55;
        c.last_task = 3;
        c.saw_entering = true;
        c.max_speed = 1.5;
        let mut m = Mock::new();
        m.intruder = "none seen yet".to_string();
        c.end_try(&mut m, 50, "CANCEL", "early");
        assert_eq!(c.k, 1);
        assert_eq!(c.phase, 0);
        assert_eq!(c.at, 1050);
        assert!(m.calls.is_empty());
        assert_eq!(
            m.logs,
            vec!["paxtest: t #1 CANCEL after 18446744073709551566 ms: early | enter task 3, entering seen 1, our max speed 1.5 m/s | car speed -1.0 m/s, driver's copy seated -1, our code: nothing | scripts: none seen yet".to_string()]
        );
        m.exists.insert(0x55);
        m.speeds.insert(0x55, 2.5);
        m.seats.insert((0x55, -1), 0x77);
        m.enter_stop = Some(("the guard".to_string(), 100));
        c.end_try(&mut m, 200, "OK", "first");
        assert_eq!(c.k, 2);
        assert_eq!(c.ok, 1);
        assert_eq!(c.at, 1200);
        assert!(m.calls.is_empty());
        assert_eq!(
            m.logs[1],
            "paxtest: t #2 OK after 100 ms: first | enter task 3, entering seen 1, our max speed 1.5 m/s | car speed 2.5 m/s, driver's copy seated 1, our code: the guard | scripts: none seen yet"
        );
        m.enter_stop = Some(("old".to_string(), 99));
        c.end_try(&mut m, 1300, "WHEEL", "third");
        assert_eq!(c.k, 3);
        assert_eq!(c.ok, 1);
        assert!(m.calls.is_empty());
        assert!(m.logs[2].contains("our code: nothing"));
        assert_eq!(c.at, 2300);
        m.enter_stop = Some(("edge".to_string(), 100));
        c.end_try(&mut m, 1400, "OK", "last");
        assert_eq!(c.k, 4);
        assert_eq!(c.ok, 2);
        assert_eq!(c.phase, 0);
        assert_eq!(c.at, 2400);
        assert!(!c.on);
        assert_eq!(
            m.logs[3],
            "paxtest: t #4 OK after 1300 ms: last | enter task 3, entering seen 1, our max speed 1.5 m/s | car speed 2.5 m/s, driver's copy seated 1, our code: edge | scripts: none seen yet"
        );
        assert_eq!(m.logs[4], "paxtest: t done 2/4 (CANCEL 1, OK 2, WHEEL 1)");
        assert_eq!(
            m.calls,
            vec![
                "lock 0".to_string(),
                "stay 0".to_string(),
                "phone 0".to_string(),
                "guard 9".to_string(),
                "copy 2".to_string(),
            ]
        );
        assert!(!m.lock);
        assert!(!m.stay);
        assert!(!m.phone);
        assert_eq!(m.guard, 9);
        assert_eq!(m.copy, 2);
    }

    #[test]
    fn step_full_pipeline_from_file_to_done() {
        let mut c = Paxtest::new();
        let mut m = Mock::new();
        m.name = "bot".to_string();
        m.write_file("\u{FEFF}paxtest name=full n=1 warp=1 hold=1000 guard=1 copy=2 lock=0 stay=0 phone=0\n");
        m.coords.insert(ME, [0.0, 0.0, 0.0]);
        m.remotes = vec![
            remote_vehicle(4, 0x6000),
            remote_player(2, COPY, 5, -1),
        ];
        m.add_car(0x6000, [100.0, 200.0, 10.0], true);
        m.headings.insert(0x6000, 0.0);
        m.seats.insert((0x6000, -1), COPY);
        m.seats.insert((0x6000, 1), ME);
        m.in_vehicle.insert((COPY, 0x6000));
        m.in_vehicle.insert((ME, 0x6000));
        m.being_jacked.insert(COPY);
        m.speeds.insert(0x6000, 6.0);
        m.rel.insert(COPY, 1);
        m.vehicle_for_map.insert(5, 0x6000);
        m.jacking = true;
        m.passenger_jack_stops = 3;
        m.enter_ok = true;
        m.enter_car = 0x6000;
        m.enter_seat = 1;
        m.task_status = 1;
        m.intruder = "none seen yet".to_string();
        c.step(&mut m, ME, 0);
        assert_eq!(
            m.logs,
            vec![
                "paxtest: reading vimp-paxtest-bot.txt".to_string(),
                "paxtest: queued: paxtest name=full n=1 warp=1 hold=1000 guard=1 copy=2 lock=0 stay=0 phone=0".to_string(),
                "paxtest: full: copy 2 warp_above 1.0".to_string(),
                "paxtest: full: guard 1, 1 tries, warp flags 1 speed 1.0 timeout 10000 wait_driver 0 lock 0 stay 0 phone 0".to_string(),
            ]
        );
        assert!(c.on);
        assert_eq!(c.phase, 1);
        assert_eq!(c.car, 0x6000);
        assert_eq!(c.at, 2500);
        assert_eq!(m.calls.len(), 6);
        assert_eq!(
            m.calls[5],
            format!("coords {} 103.0000 200.0000 10.5000", ME)
        );
        c.step(&mut m, ME, 2499);
        assert_eq!(c.phase, 1);
        assert_eq!(m.calls.len(), 6);
        c.step(&mut m, ME, 2500);
        assert_eq!(c.phase, 2);
        assert_eq!(c.fired, 2500);
        assert_eq!(c.car, 0x6000);
        assert_eq!(c.seat, 1);
        assert_eq!(c.k, 0);
        assert_eq!(m.logs.len(), 4);
        assert_eq!(m.calls.len(), 7);
        assert_eq!(
            m.calls[6],
            format!(
                "enter_nearest {} 2500 warp=1 flags=1 speed=1.00 timeout=10000 wait_driver=0 warp_above=1.00",
                ME
            )
        );
        c.step(&mut m, ME, 2501);
        assert_eq!(c.k, 0);
        assert_eq!(c.seated_at, 2501);
        assert_eq!(c.jack_seen, 1);
        assert!(c.was_in);
        assert_eq!(
            c.trace_was,
            "wheel copy, rel 1, copy in car 1 being jacked 1 | us seat 1 jacking 1 entering 0 | doors open 0 0"
        );
        assert_eq!(m.logs.len(), 5);
        assert_eq!(
            m.logs[4],
            "paxtest: full #1 +1 ms: wheel copy, rel 1, copy in car 1 being jacked 1 | us seat 1 jacking 1 entering 0 | doors open 0 0 | our tasks: | controls: none"
        );
        c.step(&mut m, ME, 3500);
        assert_eq!(c.k, 0);
        assert_eq!(c.jack_seen, 1);
        assert_eq!(c.seated_at, 2501);
        assert_eq!(m.logs.len(), 5);
        c.step(&mut m, ME, 3501);
        assert_eq!(c.k, 1);
        assert_eq!(c.ok, 1);
        assert_eq!(c.phase, 0);
        assert_eq!(c.at, 4501);
        assert!(!c.on);
        assert_eq!(m.logs.len(), 7);
        assert_eq!(
            m.logs[5],
            "paxtest: full #1 OK after 1001 ms: in seat 1 1 s, the copy at the wheel (pulls started 1, stopped by the guard 3) | enter task 1, entering seen 0, our max speed 0.0 m/s | car speed 6.0 m/s, driver's copy seated 1, our code: nothing | scripts: none seen yet"
        );
        assert_eq!(m.logs[6], "paxtest: full done 1/1 (OK 1)");
        assert_eq!(
            m.calls[7..].to_vec(),
            vec![
                "lock 1".to_string(),
                "stay 1".to_string(),
                "phone 1".to_string(),
                "guard 7".to_string(),
                "copy 8".to_string(),
            ]
        );
        assert!(m.lock);
        assert!(m.stay);
        assert!(m.phone);
        assert_eq!(m.guard, 7);
        assert_eq!(m.copy, 8);
    }
}
