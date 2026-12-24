use crate::natives::joaat_str;
use crate::paxleave::{Act, Leave, K_GIVE_UP_MS};
use crate::population::Population;

pub const K_REACH_M: f32 = 7.0;
pub const K_NO_SEAT: i32 = -3;
pub const K_GUARD_BACK: i32 = 1;
pub const K_GUARD_CLEAR: i32 = 2;
pub const K_GUARD_TASK161: i32 = 4;
pub const K_COPY_FLAG: i32 = 1;
pub const K_COPY_SOFT: i32 = 2;
pub const K_COPY_HARD: i32 = 4;
pub const K_COPY_EXCLUSIVE: i32 = 8;
pub const K_EXCLUSIVE_EVERY_MS: u64 = 2000;
pub const K_EXCLUSIVE_STALE_MS: u64 = 5000;

#[derive(Debug, Clone, PartialEq)]
pub struct EnterOpts {
    pub warp: bool,
    pub flags: i32,
    pub speed: f32,
    pub timeout_ms: i32,
    pub wait_driver: bool,
    pub warp_above: f32,
}

impl Default for EnterOpts {
    fn default() -> Self {
        EnterOpts {
            warp: false,
            flags: 1,
            speed: 1.0,
            timeout_ms: 10000,
            wait_driver: false,
            warp_above: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub enter_no_jack: bool,
    pub enter_lock_door: bool,
    pub passenger_key: i32,
    pub passenger_seats: i32,
    pub passenger_stay: bool,
    pub passenger_flag: i32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            enter_no_jack: true,
            enter_lock_door: true,
            passenger_key: i32::from(b'G'),
            passenger_seats: 1,
            passenger_stay: true,
            passenger_flag: 184,
        }
    }
}

fn atoi_prefix(text: &str) -> i32 {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut sign = 1i64;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        if bytes[i] == b'-' {
            sign = -1;
        }
        i += 1;
    }
    let mut value: i64 = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        value = value.saturating_mul(10).saturating_add(i64::from(bytes[i] - b'0'));
        i += 1;
    }
    let v = sign.saturating_mul(value);
    v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

impl Config {
    pub fn from_ini(
        enter_no_jack: Option<&str>,
        enter_lock_door: Option<&str>,
        passenger_key: Option<&str>,
        passenger_seats: Option<&str>,
        passenger_stay: Option<&str>,
        passenger_flag: Option<&str>,
    ) -> Config {
        let key = vimp_ui::key_by_name(passenger_key.unwrap_or("G"));
        let flag = atoi_prefix(passenger_flag.unwrap_or("184")).clamp(0, 1000);
        Config {
            enter_no_jack: enter_no_jack.unwrap_or("1") != "0",
            enter_lock_door: enter_lock_door.unwrap_or("1") != "0",
            passenger_key: key,
            passenger_seats: if passenger_seats.unwrap_or("model") == "max" { 0 } else { 1 },
            passenger_stay: passenger_stay.unwrap_or("1") != "0",
            passenger_flag: flag,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub id: u16,
    pub kind_player: bool,
    pub spawned: bool,
    pub ped: u64,
    pub name: String,
}

pub trait Host: crate::population::Host {
    fn my_id(&mut self) -> u16;
    fn server_seats(&mut self, net: u16) -> Option<Vec<(i8, u16)>>;
    fn net_of_vehicle(&mut self, v: u64) -> u16;
    fn remotes(&mut self) -> Vec<Remote>;
    fn entity_exists(&mut self, e: u64) -> bool;
    fn entity_dead(&mut self, e: u64) -> bool;
    fn ref_of(&mut self, ptr: u64) -> Option<u64>;
    fn entity_speed(&mut self, e: u64) -> f32;
    fn model_of(&mut self, v: u64) -> u64;
    fn model_seats(&mut self, model: u64) -> i32;
    fn max_passengers(&mut self, v: u64) -> i32;
    fn seat_is_free(&mut self, v: u64, seat: i32) -> bool;
    fn ped_in_seat(&mut self, v: u64, seat: i32) -> u64;
    fn individual_door_lock(&mut self, v: u64, door: i32) -> i32;
    fn door_lock_status(&mut self, v: u64) -> i32;
    fn set_individual_door_locked(&mut self, v: u64, door: i32, state: i32);
    fn set_doors_locked(&mut self, v: u64, state: i32);
    fn set_door_lock_here(&mut self, v: u64, was: i32);
    fn clear_door_lock_here(&mut self);
    fn chat_note(&mut self, tag: &str, text: &str);
    fn ped_in_vehicle(&mut self, ped: u64, v: u64) -> bool;
    fn ped_jacking(&mut self, me: u64) -> bool;
    fn jack_target(&mut self, me: u64) -> u64;
    fn task_active(&mut self, me: u64, task: i32) -> bool;
    fn set_ped_config_flag(&mut self, me: u64, flag: i32, on: bool);
    fn set_ped_into_vehicle(&mut self, ped: u64, v: u64, seat: i32);
    fn task_enter_vehicle(&mut self, me: u64, v: u64, timeout_ms: i32, seat: i32, speed: f32, flags: i32);
    fn clear_ped_tasks(&mut self, me: u64);
    fn clear_ped_tasks_immediately(&mut self, me: u64);
    fn task_leave_vehicle(&mut self, me: u64, v: u64, flags: i32);
    fn set_exclusive_driver(&mut self, v: u64, ped: u64) -> bool;
    fn ped_being_jacked(&mut self, ped: u64) -> bool;
    fn control_just_pressed(&mut self, group: i32, action: u32) -> bool;
    fn control_pressed(&mut self, group: i32, action: u32) -> bool;
    fn game_in_front(&mut self) -> bool;
    fn ui_typing(&mut self) -> bool;
    fn ui_menu_open(&mut self) -> bool;
    fn key_down_state(&mut self, vk: i32) -> i16;
}

#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub key_down: bool,
    pub pressed_at: u64,
    pub tries: i32,
    pub car: u64,
    pub seat: i32,
    pub since: u64,
    pub leaving_until: u64,
    pub leave: Leave,
    pub sat: bool,
    pub flag_set: bool,
    pub said_ours: bool,
    pub said_kept: bool,
    pub put_back: i32,
    pub drivers_seated: i32,
    pub jack_stops: i32,
    pub locked_car: u64,
    pub door_was: i32,
    pub car_was: i32,
    pub locked_at: u64,
    pub pend_car: u64,
    pub pend_seat: i32,
    pub pend_until: u64,
    pub pend_opts: EnterOpts,
}

impl Default for State {
    fn default() -> Self {
        State {
            key_down: false,
            pressed_at: 0,
            tries: 0,
            car: 0,
            seat: K_NO_SEAT,
            since: 0,
            leaving_until: 0,
            leave: Leave::default(),
            sat: false,
            flag_set: false,
            said_ours: false,
            said_kept: false,
            put_back: 0,
            drivers_seated: 0,
            jack_stops: 0,
            locked_car: 0,
            door_was: 0,
            car_was: 1,
            locked_at: 0,
            pend_car: 0,
            pend_seat: K_NO_SEAT,
            pend_until: 0,
            pend_opts: EnterOpts::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Passenger {
    pub state: State,
    pub config: Config,
    pub population: Population,
    pub guard_mode: i32,
    pub copy_mode: i32,
    pub exclusive_car: u64,
    pub exclusive_copy: u64,
    pub exclusive_at: u64,
    pub copy_fixes: i32,
    pub last_seat_try: u64,
}

impl Default for Passenger {
    fn default() -> Self {
        Passenger::new()
    }
}

impl Passenger {
    pub fn new() -> Self {
        Passenger {
            state: State::default(),
            config: Config::default(),
            population: Population::new(),
            guard_mode: K_GUARD_BACK | K_GUARD_CLEAR | K_GUARD_TASK161,
            copy_mode: K_COPY_EXCLUSIVE,
            exclusive_car: 0,
            exclusive_copy: 0,
            exclusive_at: 0,
            copy_fixes: 0,
            last_seat_try: 0,
        }
    }

    fn net_of_vehicle<H: Host>(&self, host: &mut H, v: u64) -> u16 {
        if v == 0 {
            0
        } else {
            host.net_of_vehicle(v)
        }
    }

    fn server_seats<H: Host>(&self, host: &mut H, v: u64) -> Option<Vec<(i8, u16)>> {
        let net = self.net_of_vehicle(host, v);
        if net == 0 {
            None
        } else {
            host.server_seats(net)
        }
    }

    fn seat_is_free<H: Host>(&self, host: &mut H, v: u64, seat: i32) -> bool {
        host.seat_is_free(v, seat) && host.ped_in_seat(v, seat) == 0
    }

    pub fn set_flag<H: Host>(&mut self, host: &mut H, me: u64, on: bool) {
        if self.config.passenger_flag == 0 || self.state.flag_set == on {
            return;
        }
        host.set_ped_config_flag(me, self.config.passenger_flag, on);
        self.state.flag_set = on;
    }

    pub fn lock_driver_door<H: Host>(&mut self, host: &mut H, v: u64, now: u64) {
        if !self.config.enter_lock_door || v == 0 {
            return;
        }
        self.state.door_was = host.individual_door_lock(v, 0);
        self.state.car_was = host.door_lock_status(v);
        host.set_individual_door_locked(v, 0, 2);
        self.state.locked_car = v;
        self.state.locked_at = now;
        host.set_door_lock_here(v, self.state.car_was);
        let net = self.net_of_vehicle(host, v);
        host.log(&format!(
            "passenger: the driver's door of vehicle {} locked here while we get in (it was {})",
            net, self.state.door_was
        ));
    }

    pub fn unlock_driver_door<H: Host>(&mut self, host: &mut H, why: &str) {
        if self.state.locked_car == 0 {
            return;
        }
        let car = self.state.locked_car;
        let mut now_lock = -1;
        if host.entity_exists(car) {
            host.set_individual_door_locked(car, 0, if self.state.door_was < 0 { 0 } else { self.state.door_was });
            now_lock = host.door_lock_status(car);
            if now_lock != self.state.car_was && self.state.car_was >= 0 && self.state.car_was <= 1 {
                host.set_doors_locked(car, 1);
                now_lock = host.door_lock_status(car);
            }
        }
        let net = self.net_of_vehicle(host, car);
        host.log(&format!(
            "passenger: the driver's door of vehicle {} back as it was ({}; lock status {}, was {})",
            net, why, now_lock, self.state.car_was
        ));
        self.state.locked_car = 0;
        host.clear_door_lock_here();
    }

    pub fn free_seat<H: Host>(&mut self, host: &mut H, v: u64, why: &mut String) -> i32 {
        let mut max = host.max_passengers(v);
        let srv = self.server_seats(host, v);
        let me_id = host.my_id();
        let taken_by_srv = |s: i32| -> bool {
            match &srv {
                None => false,
                Some(list) => list
                    .iter()
                    .any(|&(key, who)| i32::from(key) == s && who != me_id),
            }
        };
        if self.config.passenger_seats == 1 {
            let model = host.model_of(v);
            let seats = host.model_seats(model);
            let mut taken = std::collections::BTreeSet::new();
            for s in -1..16 {
                if host.ped_in_seat(v, s) != 0 || taken_by_srv(s) {
                    taken.insert(s);
                }
            }
            if let Some(list) = &srv {
                for &(s, who) in list {
                    if who != me_id {
                        taken.insert(i32::from(s));
                    }
                }
            }
            if seats > 0 && taken.len() as i32 >= seats {
                *why = format!("{} seats, {} taken", seats, taken.len());
                return K_NO_SEAT;
            }
            if seats > 0 && max > seats - 1 {
                max = seats - 1;
            }
            if seats <= 0 && (max <= 0 || max > 15) {
                max = 1;
            }
        }
        if max <= 0 || max > 15 {
            *why = "no passenger seat".to_string();
            return K_NO_SEAT;
        }
        for s in 0..max {
            if self.seat_is_free(host, v, s) && !taken_by_srv(s) {
                return s;
            }
        }
        *why = "its passenger seats are taken".to_string();
        K_NO_SEAT
    }

    pub fn driver_other<H: Host>(&self, host: &mut H, v: u64) -> u16 {
        let Some(list) = self.server_seats(host, v) else {
            return 0;
        };
        let me_id = host.my_id();
        for &(s, who) in &list {
            if i32::from(s) == -1 {
                return if who == me_id { 0 } else { who };
            }
        }
        0
    }

    pub fn driver_copy<H: Host>(&self, host: &mut H, v: u64) -> u64 {
        let d = self.driver_other(host, v);
        if d == 0 {
            return 0;
        }
        for r in host.remotes() {
            if r.id == d && r.kind_player && r.spawned && host.entity_exists(r.ped) {
                return r.ped;
            }
        }
        0
    }

    pub fn report_seat<H: Host>(&mut self, host: &mut H, v: u64, seat: i32) -> i32 {
        if !self.config.passenger_stay
            || seat != -1
            || self.state.car == 0
            || v != self.state.car
            || self.state.seat < 0
        {
            return seat;
        }
        let driver = self.driver_other(host, v);
        if driver == 0 {
            return seat;
        }
        if !self.state.said_kept {
            self.state.said_kept = true;
            host.log(&format!(
                "passenger: the game has us at the wheel #{} holds: seat {} sent, not the wheel",
                driver, self.state.seat
            ));
        }
        self.state.seat
    }

    pub fn set_exclusive<H: Host>(&mut self, host: &mut H, v: u64, copy: u64, now: u64) {
        let same = self.exclusive_car == v && self.exclusive_copy == copy;
        if !host.set_exclusive_driver(v, copy) {
            return;
        }
        self.exclusive_car = v;
        self.exclusive_copy = copy;
        self.exclusive_at = now;
        if !same {
            let net = self.net_of_vehicle(host, v);
            host.log(&format!(
                "passenger: vehicle {}: the driver's copy is its only driver",
                net
            ));
        }
    }

    pub fn clear_exclusive<H: Host>(&mut self, host: &mut H) {
        if self.exclusive_car == 0 {
            return;
        }
        let car = self.exclusive_car;
        if host.entity_exists(car) {
            host.set_exclusive_driver(car, 0);
        }
        self.exclusive_car = 0;
        self.exclusive_copy = 0;
    }

    pub fn guard_copy<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if self.copy_mode == 0 {
            return;
        }
        let car = self.state.car;
        let copy = self.driver_copy(host, car);
        if copy == 0 || copy == me {
            return;
        }
        if (self.copy_mode & K_COPY_EXCLUSIVE) != 0
            && (self.exclusive_car != car
                || self.exclusive_copy != copy
                || now.wrapping_sub(self.exclusive_at) >= K_EXCLUSIVE_EVERY_MS)
        {
            self.set_exclusive(host, car, copy, now);
        }
        if (self.copy_mode & K_COPY_FLAG) != 0 {
            host.set_ped_config_flag(copy, 26, true);
        }
        let pulled = host.ped_being_jacked(copy);
        let at_wheel = host.ped_in_seat(car, -1) == copy;
        if !pulled && at_wheel {
            return;
        }
        let seated = host.ped_in_seat(car, -1);
        if seated != 0 && !at_wheel {
            return;
        }
        if (self.copy_mode & K_COPY_HARD) != 0 {
            host.clear_ped_tasks_immediately(copy);
            host.set_ped_into_vehicle(copy, car, -1);
        } else if (self.copy_mode & K_COPY_SOFT) != 0 && pulled {
            host.clear_ped_tasks(copy);
        } else {
            return;
        }
        self.copy_fixes += 1;
        if self.copy_fixes <= 3 || self.copy_fixes % 20 == 0 {
            let net = self.net_of_vehicle(host, car);
            let what = if pulled { "was being pulled out" } else { "was off the wheel" };
            let how = if (self.copy_mode & K_COPY_HARD) != 0 {
                "cleared and back at the wheel"
            } else {
                "its task cleared"
            };
            host.log(&format!(
                "passenger: the driver's copy in vehicle {} {}: {} ({} so far, copy {})",
                net, what, how, self.copy_fixes, self.copy_mode
            ));
        }
    }

    pub fn guard<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if self.config.passenger_flag != 0 {
            host.set_ped_config_flag(me, self.config.passenger_flag, true);
        }
        let mut jacking = host.ped_jacking(me);
        if !jacking && (self.guard_mode & K_GUARD_TASK161) != 0 && host.task_active(me, 161) {
            jacking = true;
        }
        if !jacking || (self.guard_mode & (K_GUARD_BACK | K_GUARD_CLEAR)) == 0 {
            self.guard_copy(host, me, now);
            return;
        }
        let car = self.state.car;
        let seat = self.state.seat;
        let at = host.ped_in_seat(car, seat);
        if at != 0 && at != me {
            return;
        }
        if (self.guard_mode & K_GUARD_CLEAR) != 0 {
            host.clear_ped_tasks_immediately(me);
        }
        host.set_ped_into_vehicle(me, car, seat);
        self.state.jack_stops += 1;
        let has_driver = self.driver_other(host, car) != 0;
        let stops = self.state.jack_stops;
        let every = if has_driver { 20 } else { 200 };
        if stops <= 3 || stops % every == 0 {
            let net = self.net_of_vehicle(host, car);
            let what = if has_driver {
                "we started pulling the driver"
            } else {
                "the game tried to move us to the wheel"
            };
            host.log(&format!(
                "passenger: {} in vehicle {} from seat {}: stopped, back in our seat ({} so far, guard {})",
                what, net, seat, stops, self.guard_mode
            ));
        }
        self.guard_copy(host, me, now);
    }

    pub fn begin_leave<H: Host>(&mut self, host: &mut H, now: u64, why: &str, ordered: bool) {
        if self.state.car == 0 || self.state.leaving_until > now {
            return;
        }
        self.state.leaving_until = now.wrapping_add(K_GIVE_UP_MS + 1000);
        self.state.leave.begin(now);
        if ordered {
            self.state.leave.orders = 1;
            self.state.leave.ordered_at = now;
        }
        let net = self.net_of_vehicle(host, self.state.car);
        host.log(&format!("passenger: leaving vehicle {} ({})", net, why));
    }

    pub fn note_leaving<H: Host>(&mut self, host: &mut H, _me: u64, now: u64, why: &str) {
        self.begin_leave(host, now, why, true);
    }

    pub fn forget<H: Host>(&mut self, host: &mut H, me: u64) {
        self.clear_exclusive(host);
        self.set_flag(host, me, false);
        self.state.jack_stops = 0;
        self.state.leaving_until = 0;
        self.state.leave = Leave::default();
        self.state.car = 0;
        self.state.seat = K_NO_SEAT;
        self.state.sat = false;
        self.state.put_back = 0;
        self.state.said_ours = false;
        self.state.said_kept = false;
    }

    pub fn leave_step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        let pulling = host.ped_jacking(me) || host.task_active(me, 161);
        let car = self.state.car;
        let speed = host.entity_speed(car);
        let s = self.state.leave.step(true, pulling, speed, now);
        if s.act == Act::Wait {
            return;
        }
        if s.act == Act::GiveUp {
            self.state.leaving_until = 0;
            let net = self.net_of_vehicle(host, car);
            host.log(&format!(
                "passenger: still in vehicle {} after {} order(s) to get out: our seat is kept again",
                net, self.state.leave.orders
            ));
            return;
        }
        if s.act == Act::StopAndOrder {
            host.clear_ped_tasks_immediately(me);
        }
        if host.ped_in_vehicle(me, car) {
            host.task_leave_vehicle(me, car, s.flags);
        }
        let net = self.net_of_vehicle(host, car);
        host.log(&format!(
            "passenger: getting out of vehicle {}: order {}, flags {}, {:.1} m/s{}",
            net,
            self.state.leave.orders,
            s.flags,
            speed,
            if pulling { ", the game's move to the wheel ended first" } else { "" }
        ));
    }

    pub fn cancel_enter<H: Host>(&mut self, host: &mut H, me: u64, why: &str) {
        if self.state.car == 0 && self.state.pend_car == 0 {
            return;
        }
        let net = if self.state.car != 0 {
            self.net_of_vehicle(host, self.state.car)
        } else {
            self.net_of_vehicle(host, self.state.pend_car)
        };
        host.clear_ped_tasks(me);
        self.clear_exclusive(host);
        self.set_flag(host, me, false);
        self.state.pend_car = 0;
        self.state.car = 0;
        self.state.seat = K_NO_SEAT;
        self.state.sat = false;
        self.state.leaving_until = 0;
        self.state.leave = Leave::default();
        self.state.jack_stops = 0;
        self.state.put_back = 0;
        self.state.said_ours = false;
        self.state.said_kept = false;
        self.unlock_driver_door(host, why);
        host.log(&format!(
            "passenger: cancelled getting into vehicle {} ({})",
            net, why
        ));
    }

    pub fn hold_scripted_seat<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if !self.config.passenger_stay || self.state.pend_car != 0 || host.entity_dead(me) {
            return;
        }
        if !host.ped_in_any_vehicle(me) {
            return;
        }
        let Some(v) = host.vehicle_ped_is_using(me) else {
            return;
        };
        if v == 0 || host.entity_dead(v) || self.driver_other(host, v) == 0 {
            return;
        }
        let mut seat = 0;
        while seat < 16 && host.ped_in_seat(v, seat) != me {
            seat += 1;
        }
        if seat == 16 {
            return;
        }
        self.state.car = v;
        self.state.seat = seat;
        self.state.since = now;
        self.state.leaving_until = 0;
        self.state.leave = Leave::default();
        self.state.sat = false;
        self.state.put_back = 0;
        let net = self.net_of_vehicle(host, v);
        let driver = self.driver_other(host, v);
        host.log(&format!(
            "passenger: in seat {} of vehicle {} without G, #{} at the wheel: the seat is held",
            seat, net, driver
        ));
    }

    pub fn stay<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if self.state.locked_car != 0 {
            if self.state.car == 0 || self.state.car != self.state.locked_car {
                self.unlock_driver_door(host, "no longer getting in");
            } else if host.ped_in_vehicle(me, self.state.car) {
                self.unlock_driver_door(host, "we sit");
            } else if now.wrapping_sub(self.state.locked_at) > 12000 {
                self.unlock_driver_door(host, "12 s passed");
            }
        }
        if self.state.car == 0 {
            self.hold_scripted_seat(host, me, now);
        }
        if self.state.car == 0 {
            return;
        }
        let car = self.state.car;
        let seat = self.state.seat;
        let exists = host.entity_exists(car);
        let dead_me = host.entity_dead(me);
        if dead_me || (exists && host.entity_dead(car)) {
            let net = self.net_of_vehicle(host, car);
            host.log(&format!(
                "passenger: {}: vehicle {}, seat {} no longer held",
                if dead_me { "we died" } else { "the car is wrecked" },
                net,
                seat
            ));
            self.unlock_driver_door(host, "no longer getting in");
            self.forget(host, me);
            return;
        }
        let in_it = exists && host.ped_in_vehicle(me, car);
        if !in_it {
            if self.config.enter_no_jack
                && !self.state.sat
                && exists
                && self.state.seat >= 0
                && host.ped_jacking(me)
            {
                let victim = host.jack_target(me);
                let mut whom: Option<String> = None;
                if victim != 0 {
                    for r in host.remotes() {
                        if r.kind_player && r.spawned && r.ped == victim {
                            whom = Some(r.name);
                            break;
                        }
                    }
                }
                if let Some(name) = whom {
                    if self.seat_is_free(host, car, seat) {
                        host.clear_ped_tasks_immediately(me);
                        host.set_ped_into_vehicle(me, car, seat);
                        if host.ped_in_seat(car, -1) == 0 {
                            host.set_ped_into_vehicle(victim, car, -1);
                        }
                        host.log(&format!(
                            "passenger: getting in, we were pulling {} out of the wheel: stopped, seated in seat {}, {} back at the wheel",
                            name, seat, name
                        ));
                        return;
                    }
                }
            }
            let exit = joaat_str("INPUT_VEH_EXIT");
            if !self.state.sat
                && exists
                && host.game_in_front()
                && !host.ui_typing()
                && !host.ui_menu_open()
                && (host.control_just_pressed(0, exit) || host.control_pressed(0, exit))
            {
                self.cancel_enter(host, me, "exit control");
                return;
            }
            if self.state.sat || !exists || now.wrapping_sub(self.state.since) > 12000 {
                let net = self.net_of_vehicle(host, car);
                if self.state.leave.on {
                    host.log(&format!(
                        "passenger: out of vehicle {} {} ms after the exit control, {} order(s)",
                        net,
                        now.wrapping_sub(self.state.leave.since),
                        self.state.leave.orders
                    ));
                }
                if self.state.put_back != 0 || self.state.jack_stops != 0 {
                    host.log(&format!(
                        "passenger: out of the car; put back in our seat {} time(s), a pull of the driver stopped {} time(s)",
                        self.state.put_back, self.state.jack_stops
                    ));
                }
                self.forget(host, me);
            }
            return;
        }
        if !self.state.sat {
            self.state.sat = true;
            let net = self.net_of_vehicle(host, car);
            host.log(&format!(
                "passenger: sitting in vehicle {}, seat {}",
                net, seat
            ));
        }
        let exit = joaat_str("INPUT_VEH_EXIT");
        if self.state.seat >= 0
            && self.state.leaving_until <= now
            && host.game_in_front()
            && !host.ui_typing()
            && !host.ui_menu_open()
            && (host.control_just_pressed(0, exit) || host.control_pressed(0, exit))
        {
            self.begin_leave(host, now, "exit control", false);
        }
        if self.state.leaving_until > now {
            self.leave_step(host, me, now);
            return;
        }
        self.state.leaving_until = 0;
        if !self.config.passenger_stay || self.state.seat < 0 {
            return;
        }
        self.guard(host, me, now);
        let driver = self.driver_other(host, car);
        let seat = self.state.seat;
        if host.ped_in_seat(car, -1) == me && host.ped_in_seat(car, seat) != me {
            if !self.seat_is_free(host, car, seat) || self.state.put_back >= 5 {
                if driver == 0 {
                    let net = self.net_of_vehicle(host, car);
                    host.log(&format!(
                        "passenger: vehicle {} has no driver: the game put us at the wheel, we drive ({} put back before)",
                        net, self.state.put_back
                    ));
                    self.state.seat = -1;
                    return;
                }
                host.log(&format!(
                    "passenger: at #{}'s wheel here and seat {} {}: we stay, sending seat {}",
                    driver,
                    seat,
                    if self.state.put_back >= 5 { "was given back 5 times" } else { "is taken now" },
                    seat
                ));
                return;
            }
            host.clear_ped_tasks_immediately(me);
            host.set_ped_into_vehicle(me, car, seat);
            self.state.put_back += 1;
            let who = if driver != 0 {
                format!("#{}", driver)
            } else {
                "an empty car".to_string()
            };
            host.log(&format!(
                "passenger: the game moved us to {}'s wheel: back in seat {} ({} so far)",
                who, seat, self.state.put_back
            ));
        }
    }

    pub fn seat_driver<H: Host>(&mut self, host: &mut H, now: u64) {
        if now.wrapping_sub(self.last_seat_try) < 500 {
            return;
        }
        if !self.config.passenger_stay
            || self.state.car == 0
            || self.state.seat < 0
            || self.state.leaving_until > now
            || !host.entity_exists(self.state.car)
        {
            return;
        }
        let car = self.state.car;
        let driver = self.driver_other(host, car);
        if driver == 0 {
            return;
        }
        let mut copy = 0u64;
        let mut copy_name = String::new();
        for r in host.remotes() {
            if r.id == driver && r.kind_player && r.spawned && host.entity_exists(r.ped) {
                copy = r.ped;
                copy_name = r.name;
                break;
            }
        }
        if copy == 0 {
            return;
        }
        let wheel = host.ped_in_seat(car, -1);
        if wheel == copy || wheel != 0 {
            return;
        }
        self.last_seat_try = now;
        host.set_ped_into_vehicle(copy, car, -1);
        self.state.drivers_seated += 1;
        let net = self.net_of_vehicle(host, car);
        host.log(&format!(
            "passenger: #{} ({}) holds the wheel of vehicle {} but its copy was not there yet: seated it ({} so far)",
            driver, copy_name, net, self.state.drivers_seated
        ));
    }

    pub fn issue<H: Host>(&mut self, host: &mut H, me: u64, v: u64, seat: i32, o: &EnterOpts, now: u64) {
        if seat >= 0 {
            self.lock_driver_door(host, v, now);
        }
        let car_speed = host.entity_speed(v);
        let warp = o.warp || (o.warp_above >= 0.0 && car_speed > o.warp_above);
        if warp && !o.warp {
            let net = self.net_of_vehicle(host, v);
            host.log(&format!(
                "passenger: vehicle {} moves at {:.1} m/s: put in seat {} at once, no walk",
                net, car_speed, seat
            ));
        }
        if warp {
            host.set_ped_into_vehicle(me, v, seat);
        } else {
            host.task_enter_vehicle(me, v, o.timeout_ms, seat, o.speed, o.flags);
        }
        if (self.copy_mode & K_COPY_EXCLUSIVE) != 0 && seat >= 0 {
            let copy = self.driver_copy(host, v);
            if copy != 0 && copy != me {
                self.set_exclusive(host, v, copy, now);
            }
        }
        self.state.car = v;
        self.state.seat = seat;
        self.state.since = now;
        self.state.leaving_until = 0;
        self.state.leave = Leave::default();
        self.state.sat = false;
        self.state.put_back = 0;
    }

    pub fn pending_step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if self.state.pend_car == 0 {
            return;
        }
        let v = self.state.pend_car;
        if !host.entity_exists(v) || host.ped_in_any_vehicle(me) {
            host.log("passenger: no longer waiting for the driver's copy (the car is gone, or we sit)");
            self.state.pend_car = 0;
            return;
        }
        let seated = host.ped_in_seat(v, -1) != 0;
        if !seated && now < self.state.pend_until {
            return;
        }
        host.log(&format!(
            "passenger: the driver's copy {}: walking to seat {} now",
            if seated { "sits at the wheel" } else { "is not seated after 2 s" },
            self.state.pend_seat
        ));
        let seat = self.state.pend_seat;
        let opts = self.state.pend_opts.clone();
        self.state.pend_car = 0;
        self.issue(host, me, v, seat, &opts, now);
    }

    pub fn enter_nearest<H: Host>(&mut self, host: &mut H, me: u64, now: u64, o: &EnterOpts) -> bool {
        if self.population.state.pos_at == -1 {
            self.population.find_pos(host, me);
        }
        if self.population.state.pos_at < 0 {
            host.log("passenger: cannot tell where the cars are (an entity's position was not found)");
            host.chat_note("seat", "cannot find the cars near you in this game build");
            return false;
        }
        let at = host.entity_coords(me);
        let mut close: Vec<(f32, u64)> = Vec::new();
        for p in host.pool_entries(2, 4096) {
            let Some(pos) = self.population.entity_pos(host, p) else {
                continue;
            };
            let dx = pos[0] - at[0];
            let dy = pos[1] - at[1];
            let dz = pos[2] - at[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 <= K_REACH_M * K_REACH_M {
                close.push((d2, p));
            }
        }
        close.sort_by(|a, b| {
            a.0.partial_cmp(&b.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.1.cmp(&b.1))
        });
        let mut saw_car = false;
        let mut why = String::new();
        for &(d2, p) in &close {
            let Some(v) = host.ref_of(p) else {
                continue;
            };
            if !host.entity_exists(v) {
                continue;
            }
            saw_car = true;
            let mut no = String::new();
            let seat = self.free_seat(host, v, &mut no);
            let net = self.net_of_vehicle(host, v);
            let name = if net != 0 {
                format!("vehicle {}", net)
            } else {
                "a car of the game's".to_string()
            };
            if seat < 0 {
                host.log(&format!(
                    "passenger: {} {:.1} m away: {}",
                    name,
                    d2.sqrt(),
                    no
                ));
                if why.is_empty() {
                    why = no;
                }
                continue;
            }
            self.set_flag(host, me, true);
            self.state.tries += 1;
            let model = host.model_of(v);
            let model_seats = host.model_seats(model);
            let max_pax = host.max_passengers(v);
            let how = if o.warp {
                "warp".to_string()
            } else {
                format!("walk, flags {}", o.flags)
            };
            host.log(&format!(
                "passenger: getting into seat {} of {} {:.1} m away (model seats {}, max passengers {}; {} so far; {})",
                seat,
                name,
                d2.sqrt(),
                model_seats,
                max_pax,
                self.state.tries,
                how
            ));
            let driver = self.driver_other(host, v);
            if o.wait_driver && driver != 0 && host.ped_in_seat(v, -1) == 0 {
                self.state.pend_car = v;
                self.state.pend_seat = seat;
                self.state.pend_until = now.wrapping_add(2000);
                self.state.pend_opts = o.clone();
                self.state.car = v;
                self.state.seat = seat;
                self.state.since = now;
                self.state.sat = false;
                host.log(&format!(
                    "passenger: #{} holds the wheel but its copy is not seated here: waiting for it",
                    driver
                ));
                return true;
            }
            self.issue(host, me, v, seat, o, now);
            return true;
        }
        host.log(&format!(
            "passenger: no car with a free passenger seat within {:.0} m{}",
            K_REACH_M,
            if saw_car { " (the near ones are full)" } else { "" }
        ));
        let note = if saw_car {
            if why.is_empty() {
                "no free passenger seat".to_string()
            } else {
                format!("no free seat: {}", why)
            }
        } else {
            "no car near".to_string()
        };
        host.chat_note("seat", &note);
        false
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if me == 0 {
            return;
        }
        if self.exclusive_car != 0
            && now.wrapping_sub(self.exclusive_at) > K_EXCLUSIVE_STALE_MS
        {
            self.clear_exclusive(host);
        }
        self.seat_driver(host, now);
        self.pending_step(host, me, now);
        self.stay(host, me, now);
        if self.config.passenger_key == 0 {
            return;
        }
        let may = host.game_in_front()
            && !host.ui_typing()
            && !host.ui_menu_open()
            && !host.entity_dead(me)
            && !host.ped_in_any_vehicle(me);
        let down = (host.key_down_state(self.config.passenger_key) as u16 & 0x8000) != 0;
        let pressed = may && down && !self.state.key_down && now.wrapping_sub(self.state.pressed_at) > 300;
        self.state.key_down = down;
        if !pressed {
            return;
        }
        if self.state.car != 0 && !self.state.sat {
            self.state.pressed_at = now;
            self.cancel_enter(host, me, "passenger key");
            return;
        }
        if now.wrapping_sub(self.state.pressed_at) <= 1000 {
            return;
        }
        self.state.pressed_at = now;
        let opts = EnterOpts::default();
        self.enter_nearest(host, me, now, &opts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet, HashSet};

    const ME: u64 = 1000;
    const ME_ID: u16 = 1;
    const CAR: u64 = 5000;
    const COPY: u64 = 6000;
    const POS_AT: i32 = 0x100;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        ped_valid: bool,
        loading: bool,
        faded: bool,
        in_any: bool,
        vehicle_using: Option<u64>,
        coords: [f32; 3],
        pools: BTreeMap<i32, Vec<u64>>,
        natives: HashSet<u64>,
        logs: Vec<String>,
        chats: Vec<(String, String)>,
        my_id: u16,
        seats_by_net: BTreeMap<u16, Vec<(i8, u16)>>,
        net_of: BTreeMap<u64, u16>,
        remotes: Vec<Remote>,
        exists: HashSet<u64>,
        dead: HashSet<u64>,
        refs: BTreeMap<u64, u64>,
        speeds: BTreeMap<u64, f32>,
        model_of: BTreeMap<u64, u64>,
        model_seats: BTreeMap<u64, i32>,
        max_pax: BTreeMap<u64, i32>,
        seat_busy: BTreeSet<(u64, i32)>,
        seats: BTreeMap<(u64, i32), u64>,
        individual: BTreeMap<(u64, i32), i32>,
        door_status: BTreeMap<u64, i32>,
        individual_sets_status: Option<i32>,
        door_ind_calls: Vec<(u64, i32, i32)>,
        doors_lock_calls: Vec<(u64, i32)>,
        door_here: Vec<(u64, i32)>,
        door_here_cleared: usize,
        in_with: BTreeSet<(u64, u64)>,
        jacking: BTreeSet<u64>,
        targets: BTreeMap<u64, u64>,
        tasks: BTreeSet<(u64, i32)>,
        flags: Vec<(u64, i32, bool)>,
        set_into: Vec<(u64, u64, i32)>,
        task_enter: Vec<(u64, u64, i32, i32, f32, i32)>,
        clear_tasks: Vec<u64>,
        clear_imm: Vec<u64>,
        task_leave: Vec<(u64, u64, i32)>,
        exclusive_calls: Vec<(u64, u64)>,
        exclusive_fault: bool,
        being_jacked: BTreeSet<u64>,
        control_just: bool,
        control_held: bool,
        control_calls: Vec<(i32, u32)>,
        game_front: bool,
        typing: bool,
        menu: bool,
        key_vk: i32,
        key_value: i16,
    }

    impl Mock {
        fn new() -> Self {
            let mut exists = HashSet::new();
            exists.insert(ME);
            Mock {
                mem: BTreeMap::new(),
                ped_valid: true,
                loading: false,
                faded: true,
                in_any: false,
                vehicle_using: None,
                coords: [0.0, 0.0, 0.0],
                pools: BTreeMap::new(),
                natives: HashSet::new(),
                logs: Vec::new(),
                chats: Vec::new(),
                my_id: ME_ID,
                seats_by_net: BTreeMap::new(),
                net_of: BTreeMap::new(),
                remotes: Vec::new(),
                exists,
                dead: HashSet::new(),
                refs: BTreeMap::new(),
                speeds: BTreeMap::new(),
                model_of: BTreeMap::new(),
                model_seats: BTreeMap::new(),
                max_pax: BTreeMap::new(),
                seat_busy: BTreeSet::new(),
                seats: BTreeMap::new(),
                individual: BTreeMap::new(),
                door_status: BTreeMap::new(),
                individual_sets_status: None,
                door_ind_calls: Vec::new(),
                doors_lock_calls: Vec::new(),
                door_here: Vec::new(),
                door_here_cleared: 0,
                in_with: BTreeSet::new(),
                jacking: BTreeSet::new(),
                targets: BTreeMap::new(),
                tasks: BTreeSet::new(),
                flags: Vec::new(),
                set_into: Vec::new(),
                task_enter: Vec::new(),
                clear_tasks: Vec::new(),
                clear_imm: Vec::new(),
                task_leave: Vec::new(),
                exclusive_calls: Vec::new(),
                exclusive_fault: false,
                being_jacked: BTreeSet::new(),
                control_just: false,
                control_held: false,
                control_calls: Vec::new(),
                game_front: true,
                typing: false,
                menu: false,
                key_vk: i32::from(b'G'),
                key_value: 0,
            }
        }

        fn write_bytes(&mut self, addr: u64, bytes: &[u8]) {
            for (i, &b) in bytes.iter().enumerate() {
                self.mem.insert(addr + i as u64, b);
            }
        }

        fn write_f32(&mut self, addr: u64, value: f32) {
            self.write_bytes(addr, &value.to_le_bytes());
        }

        fn set_pos(&mut self, entity: u64, pos: [f32; 3]) {
            for i in 0..3 {
                self.write_f32(entity + POS_AT as u64 + i as u64 * 4, pos[i]);
            }
        }

        fn car(&mut self, v: u64, net: u16, pos: [f32; 3]) -> u64 {
            self.exists.insert(v);
            self.net_of.insert(v, net);
            self.set_pos(v, pos);
            self.model_of.insert(v, 101);
            self.model_seats.insert(101, 4);
            self.max_pax.insert(v, 3);
            v
        }

        fn pool_car(&mut self, v: u64, pos: [f32; 3]) {
            self.set_pos(v, pos);
            self.refs.insert(v, v);
            self.pools.entry(2).or_default().push(v);
        }

        fn logs_with(&self, needle: &str) -> usize {
            self.logs.iter().filter(|l| l.contains(needle)).count()
        }

        fn read_f32_bytes(&self, addr: u64) -> Option<f32> {
            let mut b = [0u8; 4];
            for i in 0..4 {
                b[i] = *self.mem.get(&(addr + i as u64))?;
            }
            Some(f32::from_le_bytes(b))
        }

        fn read_u64_bytes(&self, addr: u64) -> Option<u64> {
            let mut b = [0u8; 8];
            for i in 0..8 {
                b[i] = *self.mem.get(&(addr + i as u64))?;
            }
            Some(u64::from_le_bytes(b))
        }
    }

    impl crate::population::Host for Mock {
        fn npcs_active(&mut self) -> bool {
            false
        }
        fn traffics_active(&mut self) -> bool {
            false
        }
        fn driven_active(&mut self) -> bool {
            false
        }
        fn parked_active(&mut self) -> bool {
            false
        }
        fn set_ped_density(&mut self, _value: f32) {}
        fn set_scenario_ped_density(&mut self, _value: f32) {}
        fn set_wandering_ped_density(&mut self, _value: f32) {}
        fn set_vehicle_density(&mut self, _value: f32) {}
        fn set_random_vehicle_density(&mut self, _value: f32) {}
        fn set_parked_vehicle_density(&mut self, _value: f32) {}
        fn set_ambient_vehicle_range(&mut self, _value: f32) -> bool {
            true
        }
        fn disable_ambient_road_population(&mut self, _disable: bool) -> bool {
            true
        }
        fn set_random_trains(&mut self, _on: bool) {}
        fn set_random_boats(&mut self, _on: bool) {}
        fn set_create_random_cops(&mut self, _on: bool) {}
        fn ped_valid(&mut self, me: u64) -> bool {
            me == ME && self.ped_valid
        }
        fn loading_screen(&mut self) -> bool {
            self.loading
        }
        fn screen_faded_in(&mut self) -> bool {
            self.faded
        }
        fn ped_in_any_vehicle(&mut self, me: u64) -> bool {
            me == ME && self.in_any
        }
        fn vehicle_ped_is_using(&mut self, me: u64) -> Option<u64> {
            if me == ME {
                self.vehicle_using
            } else {
                None
            }
        }
        fn set_entity_as_mission_entity(&mut self, _vehicle: u64) {}
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            if entity == ME {
                self.coords
            } else {
                [0.0; 3]
            }
        }
        fn clear_area(&mut self, _at: [f32; 3], _radius: f32) -> bool {
            true
        }
        fn resolve_entity(&mut self, _me: u64) -> Option<u64> {
            None
        }
        fn read_f32(&mut self, addr: u64) -> Option<f32> {
            self.read_f32_bytes(addr)
        }
        fn read_u64(&mut self, addr: u64) -> Option<u64> {
            self.read_u64_bytes(addr)
        }
        fn pool_entries(&mut self, kind: i32, limit: usize) -> Vec<u64> {
            self.pools
                .get(&kind)
                .map(|v| v.iter().copied().take(limit).collect())
                .unwrap_or_default()
        }
        fn native_exists(&mut self, hash: u64) -> bool {
            self.natives.contains(&hash)
        }
        fn insert_pop_sphere(&mut self) -> Option<i32> {
            None
        }
        fn remove_pop_sphere(&mut self, _id: i32) -> bool {
            true
        }
        fn generators(&mut self, _on: bool) -> bool {
            true
        }
        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> u16 {
            self.my_id
        }
        fn server_seats(&mut self, net: u16) -> Option<Vec<(i8, u16)>> {
            self.seats_by_net.get(&net).cloned()
        }
        fn net_of_vehicle(&mut self, v: u64) -> u16 {
            self.net_of.get(&v).copied().unwrap_or(0)
        }
        fn remotes(&mut self) -> Vec<Remote> {
            self.remotes.clone()
        }
        fn entity_exists(&mut self, e: u64) -> bool {
            self.exists.contains(&e)
        }
        fn entity_dead(&mut self, e: u64) -> bool {
            self.dead.contains(&e)
        }
        fn ref_of(&mut self, ptr: u64) -> Option<u64> {
            self.refs.get(&ptr).copied()
        }
        fn entity_speed(&mut self, e: u64) -> f32 {
            self.speeds.get(&e).copied().unwrap_or(0.0)
        }
        fn model_of(&mut self, v: u64) -> u64 {
            self.model_of.get(&v).copied().unwrap_or(1)
        }
        fn model_seats(&mut self, model: u64) -> i32 {
            self.model_seats.get(&model).copied().unwrap_or(4)
        }
        fn max_passengers(&mut self, v: u64) -> i32 {
            self.max_pax.get(&v).copied().unwrap_or(3)
        }
        fn seat_is_free(&mut self, v: u64, seat: i32) -> bool {
            !self.seat_busy.contains(&(v, seat))
        }
        fn ped_in_seat(&mut self, v: u64, seat: i32) -> u64 {
            self.seats.get(&(v, seat)).copied().unwrap_or(0)
        }
        fn individual_door_lock(&mut self, v: u64, door: i32) -> i32 {
            self.individual.get(&(v, door)).copied().unwrap_or(1)
        }
        fn door_lock_status(&mut self, v: u64) -> i32 {
            self.door_status.get(&v).copied().unwrap_or(1)
        }
        fn set_individual_door_locked(&mut self, v: u64, door: i32, state: i32) {
            self.door_ind_calls.push((v, door, state));
            self.individual.insert((v, door), state);
            if let Some(s) = self.individual_sets_status {
                self.door_status.insert(v, s);
            }
        }
        fn set_doors_locked(&mut self, v: u64, state: i32) {
            self.doors_lock_calls.push((v, state));
            self.door_status.insert(v, state);
        }
        fn set_door_lock_here(&mut self, v: u64, was: i32) {
            self.door_here.push((v, was));
        }
        fn clear_door_lock_here(&mut self) {
            self.door_here_cleared += 1;
        }
        fn chat_note(&mut self, tag: &str, text: &str) {
            self.chats.push((tag.to_string(), text.to_string()));
        }
        fn ped_in_vehicle(&mut self, ped: u64, v: u64) -> bool {
            self.in_with.contains(&(ped, v))
        }
        fn ped_jacking(&mut self, me: u64) -> bool {
            self.jacking.contains(&me)
        }
        fn jack_target(&mut self, me: u64) -> u64 {
            self.targets.get(&me).copied().unwrap_or(0)
        }
        fn task_active(&mut self, me: u64, task: i32) -> bool {
            self.tasks.contains(&(me, task))
        }
        fn set_ped_config_flag(&mut self, me: u64, flag: i32, on: bool) {
            self.flags.push((me, flag, on));
        }
        fn set_ped_into_vehicle(&mut self, ped: u64, v: u64, seat: i32) {
            self.set_into.push((ped, v, seat));
            if v == 0 {
                return;
            }
            let old: Vec<(u64, i32)> = self
                .seats
                .iter()
                .filter(|(_, &who)| who == ped)
                .map(|(&key, _)| key)
                .collect();
            for key in old {
                self.seats.remove(&key);
            }
            let old_with: Vec<(u64, u64)> = self
                .in_with
                .iter()
                .copied()
                .filter(|&(who, _)| who == ped)
                .collect();
            for key in old_with {
                self.in_with.remove(&key);
            }
            self.seats.insert((v, seat), ped);
            self.in_with.insert((ped, v));
        }
        fn task_enter_vehicle(&mut self, me: u64, v: u64, timeout_ms: i32, seat: i32, speed: f32, flags: i32) {
            self.task_enter.push((me, v, timeout_ms, seat, speed, flags));
        }
        fn clear_ped_tasks(&mut self, me: u64) {
            self.clear_tasks.push(me);
        }
        fn clear_ped_tasks_immediately(&mut self, me: u64) {
            self.clear_imm.push(me);
        }
        fn task_leave_vehicle(&mut self, me: u64, v: u64, flags: i32) {
            self.task_leave.push((me, v, flags));
        }
        fn set_exclusive_driver(&mut self, v: u64, ped: u64) -> bool {
            self.exclusive_calls.push((v, ped));
            !self.exclusive_fault
        }
        fn ped_being_jacked(&mut self, ped: u64) -> bool {
            self.being_jacked.contains(&ped)
        }
        fn control_just_pressed(&mut self, group: i32, action: u32) -> bool {
            self.control_calls.push((group, action));
            self.control_just
        }
        fn control_pressed(&mut self, group: i32, action: u32) -> bool {
            self.control_calls.push((group, action));
            self.control_held
        }
        fn game_in_front(&mut self) -> bool {
            self.game_front
        }
        fn ui_typing(&mut self) -> bool {
            self.typing
        }
        fn ui_menu_open(&mut self) -> bool {
            self.menu
        }
        fn key_down_state(&mut self, vk: i32) -> i16 {
            if vk == self.key_vk {
                self.key_value
            } else {
                0
            }
        }
    }

    #[test]
    fn config_and_seat_helpers() {
        let d = Config::default();
        assert!(d.enter_no_jack && d.enter_lock_door && d.passenger_stay);
        assert_eq!(d.passenger_key, i32::from(b'G'));
        assert_eq!(d.passenger_seats, 1);
        assert_eq!(d.passenger_flag, 184);

        let c = Config::from_ini(Some("0"), Some("0"), Some("F"), Some("max"), Some("0"), Some("9999"));
        assert!(!c.enter_no_jack && !c.enter_lock_door && !c.passenger_stay);
        assert_eq!(c.passenger_key, i32::from(b'F'));
        assert_eq!(c.passenger_seats, 0);
        assert_eq!(c.passenger_flag, 1000);

        let c2 = Config::from_ini(None, None, None, None, None, Some("-5"));
        assert!(c2.enter_no_jack && c2.enter_lock_door && c2.passenger_stay);
        assert_eq!(c2.passenger_key, i32::from(b'G'));
        assert_eq!(c2.passenger_seats, 1);
        assert_eq!(c2.passenger_flag, 0);

        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        host.seats_by_net.insert(7, vec![(-1, 2), (0, 3)]);
        assert_eq!(p.driver_other(&mut host, CAR), 2);
        let mut why = String::new();
        assert_eq!(p.free_seat(&mut host, CAR, &mut why), 1);
        assert!(why.is_empty());

        host.seats_by_net.insert(7, vec![(-1, 2), (0, 3), (1, 4)]);
        host.seats.insert((CAR, 2), 999);
        assert_eq!(p.free_seat(&mut host, CAR, &mut why), K_NO_SEAT);
        assert_eq!(why, "4 seats, 4 taken");

        let mut host = Mock::new();
        let mut p = Passenger::new();
        p.config.passenger_seats = 0;
        host.car(CAR, 7, [0.0; 3]);
        host.seats_by_net.insert(7, vec![(-1, 2), (0, 3), (1, 4)]);
        let mut why = String::new();
        assert_eq!(p.free_seat(&mut host, CAR, &mut why), 2);
        host.seats_by_net.insert(7, vec![(-1, 2), (0, 3), (1, 4), (2, 5)]);
        let mut why = String::new();
        assert_eq!(p.free_seat(&mut host, CAR, &mut why), K_NO_SEAT);
        assert_eq!(why, "its passenger seats are taken");

        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        host.model_seats.insert(101, 0);
        host.max_pax.insert(CAR, 0);
        host.seat_busy.insert((CAR, 0));
        let mut why = String::new();
        assert_eq!(p.free_seat(&mut host, CAR, &mut why), K_NO_SEAT);
        assert_eq!(why, "its passenger seats are taken");
        host.seat_busy.remove(&(CAR, 0));
        assert_eq!(p.free_seat(&mut host, CAR, &mut why), 0);

        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        host.max_pax.insert(CAR, 0);
        let mut why = String::new();
        assert_eq!(p.free_seat(&mut host, CAR, &mut why), K_NO_SEAT);
        assert_eq!(why, "no passenger seat");

        host.max_pax.insert(CAR, 3);
        host.seats_by_net.insert(7, vec![(-1, ME_ID)]);
        assert_eq!(p.driver_other(&mut host, CAR), 0);
        host.seats_by_net.remove(&7);
        let mut p = Passenger::new();
        p.state.car = CAR;
        p.state.seat = 1;
        assert_eq!(p.report_seat(&mut host, CAR, -1), -1);
        host.seats_by_net.insert(7, vec![(-1, 2)]);
        assert_eq!(p.report_seat(&mut host, CAR, -1), 1);
        assert_eq!(
            host.logs_with("passenger: the game has us at the wheel #2 holds: seat 1 sent, not the wheel"),
            1
        );
        assert_eq!(p.report_seat(&mut host, CAR, -1), 1);
        assert_eq!(host.logs_with("the game has us at the wheel"), 1);
        assert_eq!(p.report_seat(&mut host, CAR, 0), 0);
        assert_eq!(p.report_seat(&mut host, 9999, -1), -1);
        p.config.passenger_stay = false;
        assert_eq!(p.report_seat(&mut host, CAR, -1), -1);
    }

    #[test]
    fn enter_nearest_selects_warps_and_reports() {
        let mut host = Mock::new();
        let mut p = Passenger::new();
        p.population.state.pos_at = POS_AT;
        host.car(CAR, 7, [3.0, 0.0, 0.0]);
        host.pool_car(CAR, [3.0, 0.0, 0.0]);
        host.door_status.insert(CAR, 1);
        host.individual.insert((CAR, 0), 3);
        let opts = EnterOpts::default();
        assert!(p.enter_nearest(&mut host, ME, 1000, &opts));
        assert_eq!(p.state.tries, 1);
        assert_eq!(p.state.car, CAR);
        assert_eq!(p.state.seat, 0);
        assert_eq!(p.state.since, 1000);
        assert!(!p.state.sat);
        assert!(p.state.flag_set);
        assert_eq!(host.flags, vec![(ME, 184, true)]);
        assert_eq!(host.task_enter, vec![(ME, CAR, 10000, 0, 1.0, 1)]);
        assert!(host.set_into.is_empty());
        assert_eq!(host.door_ind_calls, vec![(CAR, 0, 2)]);
        assert_eq!(host.door_here, vec![(CAR, 1)]);
        assert_eq!(
            host.logs_with("passenger: getting into seat 0 of vehicle 7 3.0 m away (model seats 4, max passengers 3; 1 so far; walk, flags 1)"),
            1
        );
        assert_eq!(
            host.logs_with("passenger: the driver's door of vehicle 7 locked here while we get in (it was 3)"),
            1
        );

        let mut host = Mock::new();
        let mut p = Passenger::new();
        p.population.state.pos_at = POS_AT;
        host.car(CAR, 7, [0.0; 3]);
        host.pool_car(CAR, [0.0; 3]);
        host.speeds.insert(CAR, 2.5);
        assert!(p.enter_nearest(&mut host, ME, 2000, &opts));
        assert_eq!(
            host.logs_with("passenger: vehicle 7 moves at 2.5 m/s: put in seat 0 at once, no walk"),
            1
        );
        assert_eq!(host.set_into, vec![(ME, CAR, 0)]);
        assert!(host.task_enter.is_empty());

        let mut host = Mock::new();
        let mut p = Passenger::new();
        p.population.state.pos_at = POS_AT;
        host.car(CAR, 7, [2.0, 0.0, 0.0]);
        host.pool_car(CAR, [2.0, 0.0, 0.0]);
        let warp = EnterOpts { warp: true, ..EnterOpts::default() };
        assert!(p.enter_nearest(&mut host, ME, 3000, &warp));
        assert_eq!(host.set_into, vec![(ME, CAR, 0)]);
        assert_eq!(
            host.logs_with("passenger: getting into seat 0 of vehicle 7 2.0 m away (model seats 4, max passengers 3; 1 so far; warp)"),
            1
        );
        assert_eq!(host.logs_with("moves at"), 0);

        let mut host = Mock::new();
        let mut p = Passenger::new();
        p.population.state.pos_at = POS_AT;
        let near = 5001;
        let far = 5100;
        host.car(near, 8, [3.0, 0.0, 0.0]);
        host.model_of.insert(near, 102);
        host.model_seats.insert(102, 1);
        host.seats.insert((near, 0), 999);
        host.car(far, 9, [5.0, 0.0, 0.0]);
        host.model_of.insert(far, 103);
        host.model_seats.insert(103, 4);
        host.pool_car(far, [5.0, 0.0, 0.0]);
        host.pool_car(near, [3.0, 0.0, 0.0]);
        assert!(p.enter_nearest(&mut host, ME, 4000, &opts));
        assert_eq!(p.state.car, far);
        assert_eq!(p.state.seat, 0);
        assert_eq!(p.state.tries, 1);
        assert_eq!(
            host.logs_with("passenger: vehicle 8 3.0 m away: 1 seats, 1 taken"),
            1
        );
        assert_eq!(
            host.logs_with("passenger: getting into seat 0 of vehicle 9 5.0 m away (model seats 4, max passengers 3; 1 so far; walk, flags 1)"),
            1
        );

        let mut host = Mock::new();
        let mut p = Passenger::new();
        p.population.state.pos_at = POS_AT;
        host.car(near, 8, [3.0, 0.0, 0.0]);
        host.model_of.insert(near, 102);
        host.model_seats.insert(102, 1);
        host.seats.insert((near, 0), 999);
        host.pool_car(near, [3.0, 0.0, 0.0]);
        assert!(!p.enter_nearest(&mut host, ME, 5000, &opts));
        assert_eq!(
            host.logs_with("passenger: no car with a free passenger seat within 7 m (the near ones are full)"),
            1
        );
        assert_eq!(
            host.chats,
            vec![("seat".to_string(), "no free seat: 1 seats, 1 taken".to_string())]
        );

        let mut host = Mock::new();
        let mut p = Passenger::new();
        p.population.state.pos_at = POS_AT;
        assert!(!p.enter_nearest(&mut host, ME, 5000, &opts));
        assert_eq!(
            host.logs_with("passenger: no car with a free passenger seat within 7 m"),
            1
        );
        assert_eq!(host.logs_with("(the near ones are full)"), 0);
        assert_eq!(host.chats, vec![("seat".to_string(), "no car near".to_string())]);

        let mut host = Mock::new();
        let mut p = Passenger::new();
        assert!(!p.enter_nearest(&mut host, ME, 5000, &opts));
        assert_eq!(
            host.logs_with("passenger: cannot tell where the cars are (an entity's position was not found)"),
            1
        );
        assert_eq!(
            host.chats,
            vec![(
                "seat".to_string(),
                "cannot find the cars near you in this game build".to_string()
            )]
        );
    }

    #[test]
    fn wait_driver_pending_seats_copy_and_walks() {
        let mut host = Mock::new();
        let mut p = Passenger::new();
        p.population.state.pos_at = POS_AT;
        host.car(CAR, 7, [2.0, 0.0, 0.0]);
        host.pool_car(CAR, [2.0, 0.0, 0.0]);
        host.seats_by_net.insert(7, vec![(-1, 2)]);
        host.exists.insert(COPY);
        host.remotes.push(Remote {
            id: 2,
            kind_player: true,
            spawned: true,
            ped: COPY,
            name: "bob".to_string(),
        });
        let opts = EnterOpts { wait_driver: true, ..EnterOpts::default() };
        assert!(p.enter_nearest(&mut host, ME, 1000, &opts));
        assert_eq!(p.state.pend_car, CAR);
        assert_eq!(p.state.pend_seat, 0);
        assert_eq!(p.state.pend_until, 3000);
        assert_eq!(p.state.car, CAR);
        assert_eq!(p.state.seat, 0);
        assert!(!p.state.sat);
        assert!(host.task_enter.is_empty());
        assert!(host.set_into.is_empty());
        assert_eq!(
            host.logs_with("passenger: #2 holds the wheel but its copy is not seated here: waiting for it"),
            1
        );

        p.seat_driver(&mut host, 1500);
        assert_eq!(host.set_into, vec![(COPY, CAR, -1)]);
        assert_eq!(p.state.drivers_seated, 1);
        assert_eq!(p.last_seat_try, 1500);
        assert_eq!(
            host.logs_with("passenger: #2 (bob) holds the wheel of vehicle 7 but its copy was not there yet: seated it (1 so far)"),
            1
        );
        p.seat_driver(&mut host, 1600);
        assert_eq!(host.set_into.len(), 1);
        p.pending_step(&mut host, ME, 1600);
        assert_eq!(p.state.pend_car, 0);
        assert_eq!(host.task_enter, vec![(ME, CAR, 10000, 0, 1.0, 1)]);
        assert_eq!(p.state.since, 1600);
        assert_eq!(
            host.logs_with("passenger: the driver's copy sits at the wheel: walking to seat 0 now"),
            1
        );
        assert_eq!(p.state.locked_car, CAR);

        let mut host = Mock::new();
        let mut p = Passenger::new();
        p.population.state.pos_at = POS_AT;
        host.car(CAR, 7, [2.0, 0.0, 0.0]);
        host.pool_car(CAR, [2.0, 0.0, 0.0]);
        host.seats_by_net.insert(7, vec![(-1, 2)]);
        assert!(p.enter_nearest(&mut host, ME, 1000, &opts));
        p.pending_step(&mut host, ME, 1000);
        assert_eq!(p.state.pend_car, CAR);
        assert!(host.task_enter.is_empty());
        p.pending_step(&mut host, ME, 3000);
        assert_eq!(p.state.pend_car, 0);
        assert_eq!(
            host.logs_with("passenger: the driver's copy is not seated after 2 s: walking to seat 0 now"),
            1
        );
        assert_eq!(host.task_enter, vec![(ME, CAR, 10000, 0, 1.0, 1)]);

        let mut host = Mock::new();
        let mut p = Passenger::new();
        p.state.pend_car = CAR;
        p.pending_step(&mut host, ME, 4000);
        assert_eq!(p.state.pend_car, 0);
        assert_eq!(
            host.logs_with("passenger: no longer waiting for the driver's copy (the car is gone, or we sit)"),
            1
        );
        host.exists.insert(CAR);
        p.state.pend_car = CAR;
        host.in_any = true;
        p.pending_step(&mut host, ME, 4100);
        assert_eq!(p.state.pend_car, 0);
        assert_eq!(
            host.logs_with("passenger: no longer waiting for the driver's copy (the car is gone, or we sit)"),
            2
        );
    }

    #[test]
    fn stay_guard_put_back_and_holder_loss() {
        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        host.seats_by_net.insert(7, vec![(-1, 2)]);
        p.state.car = CAR;
        p.state.seat = 0;
        p.state.since = 1000;
        host.seats.insert((CAR, 0), ME);
        host.in_with.insert((ME, CAR));
        p.stay(&mut host, ME, 1000);
        assert!(p.state.sat);
        assert_eq!(host.logs_with("passenger: sitting in vehicle 7, seat 0"), 1);
        assert_eq!(host.flags, vec![(ME, 184, true)]);

        host.jacking.insert(ME);
        p.stay(&mut host, ME, 2000);
        assert_eq!(p.state.jack_stops, 1);
        assert_eq!(host.clear_imm, vec![ME]);
        assert_eq!(host.set_into, vec![(ME, CAR, 0)]);
        assert_eq!(
            host.logs_with("passenger: we started pulling the driver in vehicle 7 from seat 0: stopped, back in our seat (1 so far, guard 7)"),
            1
        );

        host.jacking.clear();
        host.set_ped_into_vehicle(ME, CAR, -1);
        host.clear_imm.clear();
        host.set_into.clear();
        p.stay(&mut host, ME, 3000);
        assert_eq!(p.state.put_back, 1);
        assert_eq!(host.clear_imm, vec![ME]);
        assert_eq!(host.set_into, vec![(ME, CAR, 0)]);
        assert_eq!(host.ped_in_seat(CAR, 0), ME);
        assert_eq!(
            host.logs_with("passenger: the game moved us to #2's wheel: back in seat 0 (1 so far)"),
            1
        );

        host.seats_by_net.remove(&7);
        p.state.put_back = 5;
        host.set_ped_into_vehicle(ME, CAR, -1);
        p.stay(&mut host, ME, 4000);
        assert_eq!(p.state.seat, -1);
        assert_eq!(
            host.logs_with("passenger: vehicle 7 has no driver: the game put us at the wheel, we drive (5 put back before)"),
            1
        );

        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        host.dead.insert(CAR);
        p.state.car = CAR;
        p.state.seat = 1;
        p.state.sat = true;
        p.stay(&mut host, ME, 1000);
        assert_eq!(
            host.logs_with("passenger: the car is wrecked: vehicle 7, seat 1 no longer held"),
            1
        );
        assert_eq!(p.state.car, 0);
        assert_eq!(p.state.seat, K_NO_SEAT);
        assert!(!p.state.sat);

        host.dead.remove(&CAR);
        host.dead.insert(ME);
        p.state.car = CAR;
        p.state.seat = 1;
        p.stay(&mut host, ME, 1100);
        assert_eq!(
            host.logs_with("passenger: we died: vehicle 7, seat 1 no longer held"),
            1
        );
        assert_eq!(p.state.car, 0);
        assert_eq!(p.state.seat, K_NO_SEAT);
    }

    #[test]
    fn door_lock_and_unlock_restores_status() {
        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        host.door_status.insert(CAR, 1);
        host.individual.insert((CAR, 0), 3);
        p.lock_driver_door(&mut host, CAR, 1000);
        assert_eq!(p.state.door_was, 3);
        assert_eq!(p.state.car_was, 1);
        assert_eq!(p.state.locked_car, CAR);
        assert_eq!(p.state.locked_at, 1000);
        assert_eq!(host.door_ind_calls, vec![(CAR, 0, 2)]);
        assert_eq!(host.door_here, vec![(CAR, 1)]);
        assert_eq!(
            host.logs_with("passenger: the driver's door of vehicle 7 locked here while we get in (it was 3)"),
            1
        );

        p.state.car = CAR;
        p.state.seat = 0;
        p.state.since = 1000;
        host.set_ped_into_vehicle(ME, CAR, 0);
        host.individual_sets_status = Some(11);
        p.stay(&mut host, ME, 1500);
        assert_eq!(p.state.locked_car, 0);
        assert_eq!(host.door_ind_calls, vec![(CAR, 0, 2), (CAR, 0, 3)]);
        assert_eq!(host.doors_lock_calls, vec![(CAR, 1)]);
        assert_eq!(host.door_here_cleared, 1);
        assert_eq!(
            host.logs_with("passenger: the driver's door of vehicle 7 back as it was (we sit; lock status 1, was 1)"),
            1
        );
        assert_eq!(host.logs_with("passenger: sitting in vehicle 7, seat 0"), 1);

        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        host.individual.insert((CAR, 0), -1);
        p.lock_driver_door(&mut host, CAR, 100);
        assert_eq!(p.state.door_was, -1);
        p.unlock_driver_door(&mut host, "we sit");
        assert_eq!(host.door_ind_calls, vec![(CAR, 0, 2), (CAR, 0, 0)]);
        assert!(host.doors_lock_calls.is_empty());
        assert_eq!(
            host.logs_with("passenger: the driver's door of vehicle 7 back as it was (we sit; lock status 1, was 1)"),
            1
        );

        let mut host = Mock::new();
        let mut p = Passenger::new();
        p.config.enter_lock_door = false;
        host.car(CAR, 7, [0.0; 3]);
        p.lock_driver_door(&mut host, CAR, 100);
        assert_eq!(p.state.locked_car, 0);
        assert!(host.door_ind_calls.is_empty());
    }

    #[test]
    fn guard_copy_modes_and_exclusive_refresh() {
        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        host.seats_by_net.insert(7, vec![(-1, 2)]);
        host.exists.insert(COPY);
        host.remotes.push(Remote {
            id: 2,
            kind_player: true,
            spawned: true,
            ped: COPY,
            name: "bob".to_string(),
        });
        host.set_ped_into_vehicle(COPY, CAR, -1);
        p.state.car = CAR;
        p.state.seat = 0;

        p.guard_copy(&mut host, ME, 1000);
        assert_eq!(host.exclusive_calls, vec![(CAR, COPY)]);
        assert_eq!(p.exclusive_car, CAR);
        assert_eq!(p.exclusive_copy, COPY);
        assert_eq!(p.exclusive_at, 1000);
        assert_eq!(p.copy_fixes, 0);
        assert_eq!(host.logs_with("passenger: vehicle 7: the driver's copy is its only driver"), 1);

        p.guard_copy(&mut host, ME, 2000);
        assert_eq!(host.exclusive_calls.len(), 1);
        p.guard_copy(&mut host, ME, 3000);
        assert_eq!(host.exclusive_calls.len(), 2);
        assert_eq!(p.exclusive_at, 3000);
        assert_eq!(host.logs_with("the driver's copy is its only driver"), 1);

        p.copy_mode = K_COPY_FLAG | K_COPY_HARD;
        host.being_jacked.insert(COPY);
        host.set_into.clear();
        host.clear_imm.clear();
        p.guard_copy(&mut host, ME, 3100);
        assert_eq!(host.flags, vec![(COPY, 26, true)]);
        assert_eq!(host.clear_imm, vec![COPY]);
        assert_eq!(host.set_into, vec![(COPY, CAR, -1)]);
        assert_eq!(p.copy_fixes, 1);
        assert_eq!(
            host.logs_with("passenger: the driver's copy in vehicle 7 was being pulled out: cleared and back at the wheel (1 so far, copy 5)"),
            1
        );

        host.being_jacked.clear();
        host.seats.remove(&(CAR, -1));
        host.set_into.clear();
        host.clear_imm.clear();
        p.guard_copy(&mut host, ME, 3200);
        assert_eq!(host.clear_imm, vec![COPY]);
        assert_eq!(host.set_into, vec![(COPY, CAR, -1)]);
        assert_eq!(p.copy_fixes, 2);
        assert_eq!(
            host.logs_with("passenger: the driver's copy in vehicle 7 was off the wheel: cleared and back at the wheel (2 so far, copy 5)"),
            1
        );

        host.set_ped_into_vehicle(COPY, CAR, -1);
        host.being_jacked.insert(COPY);
        p.copy_mode = K_COPY_SOFT;
        host.clear_tasks.clear();
        host.clear_imm.clear();
        p.guard_copy(&mut host, ME, 3300);
        assert_eq!(host.clear_tasks, vec![COPY]);
        assert!(host.clear_imm.is_empty());
        assert_eq!(p.copy_fixes, 3);
        assert_eq!(
            host.logs_with("passenger: the driver's copy in vehicle 7 was being pulled out: its task cleared (3 so far, copy 2)"),
            1
        );

        host.being_jacked.clear();
        host.seats.remove(&(CAR, -1));
        host.clear_tasks.clear();
        p.guard_copy(&mut host, ME, 3400);
        assert!(host.clear_tasks.is_empty());
        assert_eq!(p.copy_fixes, 3);

        host.seats.insert((CAR, -1), 999);
        host.being_jacked.insert(COPY);
        host.clear_imm.clear();
        host.clear_tasks.clear();
        p.guard_copy(&mut host, ME, 3500);
        assert!(host.clear_imm.is_empty());
        assert!(host.clear_tasks.is_empty());
        assert_eq!(p.copy_fixes, 3);

        p.exclusive_car = CAR;
        p.exclusive_copy = COPY;
        p.exclusive_at = 1000;
        p.copy_mode = 0;
        p.state.car = 0;
        host.exclusive_calls.clear();
        host.set_into.clear();
        p.step(&mut host, ME, 6001);
        assert_eq!(host.exclusive_calls, vec![(CAR, 0)]);
        assert_eq!(p.exclusive_car, 0);
        assert_eq!(p.exclusive_copy, 0);

        p.exclusive_car = 999;
        p.exclusive_copy = COPY;
        p.clear_exclusive(&mut host);
        assert_eq!(p.exclusive_car, 0);
        assert_eq!(p.exclusive_copy, 0);
        assert_eq!(host.exclusive_calls, vec![(CAR, 0)]);
    }

    #[test]
    fn leave_exit_control_give_up_and_cancel() {
        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        p.state.car = CAR;
        p.state.seat = 0;
        p.state.since = 0;
        host.set_ped_into_vehicle(ME, CAR, 0);
        host.control_held = true;
        p.stay(&mut host, ME, 1000);
        assert_eq!(p.state.leaving_until, 9000);
        assert_eq!(p.state.leave.orders, 1);
        assert_eq!(p.state.leave.ordered_at, 1000);
        assert_eq!(host.task_leave, vec![(ME, CAR, 0)]);
        assert_eq!(host.logs_with("passenger: leaving vehicle 7 (exit control)"), 1);
        assert_eq!(
            host.logs_with("passenger: getting out of vehicle 7: order 1, flags 0, 0.0 m/s"),
            1
        );

        host.control_held = false;
        p.stay(&mut host, ME, 2500);
        assert_eq!(p.state.leave.orders, 2);
        assert_eq!(host.task_leave.len(), 2);
        assert_eq!(
            host.logs_with("passenger: getting out of vehicle 7: order 2, flags 0, 0.0 m/s"),
            1
        );

        host.jacking.insert(ME);
        p.stay(&mut host, ME, 3000);
        assert_eq!(p.state.leave.orders, 3);
        assert_eq!(p.state.leave.stops, 1);
        assert_eq!(host.clear_imm, vec![ME]);
        assert_eq!(host.task_leave.len(), 3);
        assert_eq!(
            host.logs_with("passenger: getting out of vehicle 7: order 3, flags 0, 0.0 m/s, the game's move to the wheel ended first"),
            1
        );

        host.jacking.clear();
        host.in_with.remove(&(ME, CAR));
        host.seats.remove(&(CAR, 0));
        p.stay(&mut host, ME, 5000);
        assert_eq!(p.state.car, 0);
        assert_eq!(p.state.seat, K_NO_SEAT);
        assert!(!p.state.sat);
        assert!(!p.state.leave.on);
        assert_eq!(p.state.leave.orders, 0);
        assert_eq!(
            host.logs_with("passenger: out of vehicle 7 4000 ms after the exit control, 3 order(s)"),
            1
        );
        assert_eq!(host.logs_with("out of the car; put back"), 0);

        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        host.set_ped_into_vehicle(ME, CAR, 0);
        p.state.car = CAR;
        p.state.seat = 0;
        p.state.sat = true;
        host.control_held = true;
        p.stay(&mut host, ME, 1000);
        assert_eq!(host.task_leave.len(), 1);
        host.control_held = false;
        p.stay(&mut host, ME, 8000);
        assert_eq!(p.state.leaving_until, 0);
        assert!(!p.state.leave.on);
        assert_eq!(p.state.leave.orders, 1);
        assert_eq!(p.state.car, CAR);
        assert_eq!(p.state.seat, 0);
        assert!(p.state.sat);
        assert_eq!(
            host.logs_with("passenger: still in vehicle 7 after 1 order(s) to get out: our seat is kept again"),
            1
        );
        p.stay(&mut host, ME, 8001);
        assert_eq!(p.state.car, CAR);
        assert_eq!(p.state.seat, 0);

        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        host.door_status.insert(CAR, 1);
        host.individual.insert((CAR, 0), 3);
        p.state.car = CAR;
        p.state.seat = 0;
        p.state.since = 1000;
        p.set_flag(&mut host, ME, true);
        p.lock_driver_door(&mut host, CAR, 1000);
        p.exclusive_car = CAR;
        p.exclusive_copy = COPY;
        p.exclusive_at = 1000;
        p.note_leaving(&mut host, ME, 5000, "seat taken");
        assert_eq!(p.state.leaving_until, 13000);
        assert_eq!(p.state.leave.orders, 1);
        assert_eq!(p.state.leave.ordered_at, 5000);
        assert_eq!(host.logs_with("passenger: leaving vehicle 7 (seat taken)"), 1);
        p.leave_step(&mut host, ME, 5000);
        assert!(host.task_leave.is_empty());
        p.cancel_enter(&mut host, ME, "exit control");
        assert_eq!(p.state.car, 0);
        assert_eq!(p.state.seat, K_NO_SEAT);
        assert!(!p.state.sat);
        assert_eq!(p.state.locked_car, 0);
        assert_eq!(p.state.leave.orders, 0);
        assert_eq!(host.clear_tasks, vec![ME]);
        assert_eq!(host.exclusive_calls, vec![(CAR, 0)]);
        assert_eq!(host.flags, vec![(ME, 184, true), (ME, 184, false)]);
        assert_eq!(host.door_ind_calls, vec![(CAR, 0, 2), (CAR, 0, 3)]);
        assert_eq!(host.door_here_cleared, 1);
        assert_eq!(
            host.logs_with("passenger: the driver's door of vehicle 7 back as it was (exit control; lock status 1, was 1)"),
            1
        );
        assert_eq!(
            host.logs_with("passenger: cancelled getting into vehicle 7 (exit control)"),
            1
        );
    }

    #[test]
    fn enter_no_jack_hold_scripted_and_step_keys() {
        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        host.seats_by_net.insert(7, vec![(-1, 2)]);
        host.exists.insert(COPY);
        host.remotes.push(Remote {
            id: 2,
            kind_player: true,
            spawned: true,
            ped: COPY,
            name: "driver".to_string(),
        });
        host.jacking.insert(ME);
        host.targets.insert(ME, COPY);
        p.state.car = CAR;
        p.state.seat = 0;
        p.state.since = 1000;
        p.state.sat = false;
        p.stay(&mut host, ME, 1500);
        assert_eq!(host.set_into, vec![(ME, CAR, 0), (COPY, CAR, -1)]);
        assert_eq!(host.clear_imm, vec![ME]);
        assert!(!p.state.sat);
        assert_eq!(
            host.logs_with("passenger: getting in, we were pulling driver out of the wheel: stopped, seated in seat 0, driver back at the wheel"),
            1
        );

        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        host.seats_by_net.insert(7, vec![(-1, 2)]);
        host.in_any = true;
        host.vehicle_using = Some(CAR);
        host.set_ped_into_vehicle(ME, CAR, 0);
        p.stay(&mut host, ME, 2000);
        assert_eq!(p.state.car, CAR);
        assert_eq!(p.state.seat, 0);
        assert_eq!(p.state.since, 2000);
        assert!(p.state.sat);
        assert_eq!(
            host.logs_with("passenger: in seat 0 of vehicle 7 without G, #2 at the wheel: the seat is held"),
            1
        );
        assert_eq!(host.logs_with("passenger: sitting in vehicle 7, seat 0"), 1);
        assert_eq!(host.flags, vec![(ME, 184, true)]);

        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        host.seats_by_net.insert(7, vec![(-1, 2)]);
        host.in_any = true;
        host.vehicle_using = Some(CAR);
        host.set_ped_into_vehicle(ME, CAR, -1);
        p.stay(&mut host, ME, 2000);
        assert_eq!(p.state.car, 0);
        assert_eq!(host.logs_with("without G"), 0);

        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 8, [0.0; 3]);
        host.in_any = true;
        host.vehicle_using = Some(CAR);
        host.set_ped_into_vehicle(ME, CAR, 0);
        p.stay(&mut host, ME, 2000);
        assert_eq!(p.state.car, 0);
        assert_eq!(host.logs_with("without G"), 0);

        let mut host = Mock::new();
        let mut p = Passenger::new();
        p.population.state.pos_at = POS_AT;
        host.car(CAR, 7, [2.0, 0.0, 0.0]);
        host.pool_car(CAR, [2.0, 0.0, 0.0]);
        host.key_value = i16::MIN;
        p.step(&mut host, ME, 1001);
        assert_eq!(p.state.tries, 1);
        assert_eq!(p.state.car, CAR);
        assert_eq!(p.state.seat, 0);
        assert_eq!(p.state.pressed_at, 1001);
        assert!(p.state.key_down);
        assert_eq!(host.task_enter, vec![(ME, CAR, 10000, 0, 1.0, 1)]);

        p.step(&mut host, ME, 1100);
        assert_eq!(p.state.tries, 1);
        assert!(p.state.key_down);
        host.key_value = 0;
        p.step(&mut host, ME, 1200);
        assert!(!p.state.key_down);
        assert_eq!(p.state.tries, 1);

        host.key_value = i16::MIN;
        p.step(&mut host, ME, 1300);
        assert!(p.state.key_down);
        assert_eq!(p.state.tries, 1);
        host.key_value = 0;
        p.step(&mut host, ME, 1350);
        assert!(!p.state.key_down);
        host.key_value = i16::MIN;
        p.step(&mut host, ME, 1400);
        assert_eq!(p.state.car, 0);
        assert_eq!(p.state.seat, K_NO_SEAT);
        assert_eq!(p.state.pressed_at, 1400);
        assert_eq!(host.clear_tasks, vec![ME]);
        assert_eq!(host.flags, vec![(ME, 184, true), (ME, 184, false)]);
        assert_eq!(host.door_ind_calls, vec![(CAR, 0, 2), (CAR, 0, 1)]);
        assert_eq!(host.door_here, vec![(CAR, 1)]);
        assert_eq!(host.door_here_cleared, 1);
        assert_eq!(
            host.logs_with("passenger: cancelled getting into vehicle 7 (passenger key)"),
            1
        );
        assert_eq!(
            host.logs_with("passenger: the driver's door of vehicle 7 back as it was (passenger key; lock status 1, was 1)"),
            1
        );

        host.key_value = 0;
        p.step(&mut host, ME, 1450);
        assert!(!p.state.key_down);
        host.key_value = i16::MIN;
        p.step(&mut host, ME, 1800);
        assert_eq!(p.state.tries, 1);
        assert_eq!(p.state.pressed_at, 1400);
        host.key_value = 0;
        p.step(&mut host, ME, 1850);
        host.key_value = i16::MIN;
        p.step(&mut host, ME, 2500);
        assert_eq!(p.state.tries, 2);
        assert_eq!(p.state.pressed_at, 2500);
        assert_eq!(p.state.car, CAR);
        assert_eq!(p.state.seat, 0);
        assert_eq!(host.task_enter.len(), 2);

        p.state.car = 0;
        p.state.seat = K_NO_SEAT;
        p.state.sat = false;
        host.key_value = 0;
        p.step(&mut host, ME, 2550);
        assert!(!p.state.key_down);
        host.typing = true;
        host.key_value = i16::MIN;
        p.step(&mut host, ME, 2600);
        assert!(p.state.key_down);
        assert_eq!(p.state.tries, 2);
        host.key_value = 0;
        p.step(&mut host, ME, 2650);
        assert!(!p.state.key_down);
        host.typing = false;
        host.menu = true;
        host.key_value = i16::MIN;
        p.step(&mut host, ME, 2700);
        assert!(p.state.key_down);
        assert_eq!(p.state.tries, 2);
        host.key_value = 0;
        p.step(&mut host, ME, 2750);
        assert!(!p.state.key_down);
        assert_eq!(p.state.tries, 2);

        let mut host = Mock::new();
        let mut p = Passenger::new();
        host.car(CAR, 7, [0.0; 3]);
        p.state.car = CAR;
        p.state.seat = 0;
        p.state.since = 0;
        p.state.sat = false;
        host.control_held = true;
        p.stay(&mut host, ME, 1000);
        assert_eq!(p.state.car, 0);
        assert_eq!(p.state.seat, K_NO_SEAT);
        assert_eq!(host.clear_tasks, vec![ME]);
        assert_eq!(
            host.logs_with("passenger: cancelled getting into vehicle 7 (exit control)"),
            1
        );
    }
}
