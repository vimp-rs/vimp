use crate::animsync::JackRefused;
use crate::drive_flow::JackHold;
use crate::vehicle_owner::{self, K_SEAT_REQUEST};
use crate::vehicle_seat::{SeatAsk, VehicleSeatState};
use crate::wire;

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn vehicle_for(&mut self, net: u16) -> u64;
    fn remote_vehicle_net(&mut self, v: u64) -> Option<u16>;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn in_any_vehicle(&mut self, me: u64) -> bool;
    fn in_vehicle(&mut self, me: u64, v: u64) -> bool;
    fn vehicle_using(&mut self, me: u64) -> u64;
    fn entering(&mut self, me: u64) -> Option<(u64, i32)>;
    fn ped_flags(&mut self, me: u64) -> Option<(bool, bool, bool, bool)>;
    fn lock_status(&mut self, v: u64) -> Option<i32>;
    fn door_open(&mut self, v: u64, door: i32) -> Option<bool>;
    fn keys(&mut self, me: u64) -> (bool, bool);
    fn game_in_front(&mut self) -> bool;
    fn intruder_text(&mut self, now: u64) -> String;
    fn leave_vehicle(&mut self, me: u64, v: u64, flags: i32);
    fn clear_ped_tasks(&mut self, me: u64);
    fn note_leaving(&mut self, me: u64, now: u64, why: &str);
    fn log(&mut self, line: String);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnterWatch {
    pub on: bool,
    pub veh: u64,
    pub net: u16,
    pub seat: i32,
    pub lock: i32,
    pub since: u64,
    pub locked: bool,
    pub ragdoll: bool,
    pub jumping: bool,
    pub climbing: bool,
    pub enter_key: bool,
    pub move_key: bool,
    pub enter_key_up: u64,
}

impl Default for EnterWatch {
    fn default() -> Self {
        EnterWatch {
            on: false,
            veh: 0,
            net: 0,
            seat: -3,
            lock: -1,
            since: 0,
            locked: false,
            ragdoll: false,
            jumping: false,
            climbing: false,
            enter_key: false,
            move_key: false,
            enter_key_up: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LeaveWatch {
    pub on: bool,
    pub veh: u64,
    pub since: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatStepState {
    pub watch: EnterWatch,
    pub leave: LeaveWatch,
    pub flags_broken: bool,
    pub exit_key: bool,
    pub broken: bool,
    pub last_in_car: u64,
    pub last_note: u64,
    pub enter_stop_by: Option<&'static str>,
    pub enter_stop_at: u64,
    pub srv_vehicles: bool,
    pub jacked_leave: i32,
}

impl Default for SeatStepState {
    fn default() -> Self {
        SeatStepState {
            watch: EnterWatch::default(),
            leave: LeaveWatch::default(),
            flags_broken: false,
            exit_key: false,
            broken: false,
            last_in_car: 0,
            last_note: 0,
            enter_stop_by: None,
            enter_stop_at: 0,
            srv_vehicles: true,
            jacked_leave: 0,
        }
    }
}

fn net_of_local<H: Host>(host: &mut H, seat: &VehicleSeatState, v: u64) -> u16 {
    if let Some(n) = host.remote_vehicle_net(v) {
        return n;
    }
    for mv in seat.my_vehicles.values() {
        if mv.veh == v {
            return mv.net;
        }
    }
    0
}

fn note_stop(st: &mut SeatStepState, by: &'static str, now: u64) {
    st.enter_stop_by = Some(by);
    st.enter_stop_at = now;
}

fn enter_watch<H: Host>(
    host: &mut H,
    w: &mut EnterWatch,
    out: &mut LeaveWatch,
    flags_broken: &mut bool,
    exit_key: &mut bool,
    enter_stop_by: &mut Option<&'static str>,
    enter_stop_at: &mut u64,
    seat_state: &mut VehicleSeatState,
    me: u64,
    srv_vehicles: bool,
    now: u64,
    v: u64,
    seat: i32,
    in_car: bool,
) {
    if v != 0 && !in_car {
        if !w.on || w.veh != v {
            *w = EnterWatch::default();
            w.on = true;
            w.veh = v;
            w.net = net_of_local(host, seat_state, v);
            w.seat = seat;
            w.since = now;
            if let Some(lock) = host.lock_status(v) {
                w.lock = lock;
            }
            host.log(format!(
                "seat: getting into vehicle {} seat {} (doors lock status {})",
                w.net, seat, w.lock
            ));
        }
        let (mut l, mut r, mut j, mut c) = (false, false, false, false);
        if !*flags_broken {
            match host.ped_flags(0) {
                Some((nl, nr, nj, nc)) => {
                    l = nl;
                    r = nr;
                    j = nj;
                    c = nc;
                }
                None => {
                    *flags_broken = true;
                    host.log(
                        "seat: reading the ped's flags failed (guarded); the enter lines go without them"
                            .to_string(),
                    );
                }
            }
        }
        let (ek, mk) = host.keys(me);
        if ek {
            w.enter_key = true;
            w.enter_key_up = 0;
        } else if w.enter_key && w.enter_key_up == 0 {
            w.enter_key_up = now;
        }
        if mk {
            w.move_key = true;
        }
        w.locked |= l;
        w.ragdoll |= r;
        w.jumping |= j;
        w.climbing |= c;
    } else if w.on {
        let took = now.wrapping_sub(w.since);
        if in_car {
            host.log(format!(
                "seat: got in vehicle {} seat {} after {} ms",
                w.net, w.seat, took
            ));
        } else {
            let mut server = "not asked (not a network car, or asked before)".to_string();
            if w.net != 0
                && seat_state.seat_ask.net == w.net
                && seat_state.seat_ask.at + 1000 >= w.since
            {
                if seat_state.seat_ask.refused_at >= w.since {
                    server = "refused".to_string();
                } else {
                    server = format!(
                        "asked; now {}",
                        vehicle_owner::veh_info_text(
                            w.net,
                            srv_vehicles,
                            &seat_state.veh_info
                        )
                    );
                }
            } else if w.net != 0 {
                server = format!(
                    "not asked this time; {}",
                    vehicle_owner::veh_info_text(w.net, srv_vehicles, &seat_state.veh_info)
                );
            }
            let ours = match *enter_stop_by {
                Some(by) if *enter_stop_at >= w.since => by,
                _ => "nothing",
            };
            let lock = if host.entity_exists(w.veh) {
                host.lock_status(w.veh).unwrap_or(-1)
            } else {
                -1
            };
            let keys = if !w.enter_key {
                format!("F/E not seen down, W A S D {}", w.move_key as u8)
            } else if w.enter_key_up != 0 {
                format!(
                    "F/E up after {} ms, W A S D {}",
                    w.enter_key_up.wrapping_sub(w.since),
                    w.move_key as u8
                )
            } else {
                format!("F/E still down, W A S D {}", w.move_key as u8)
            };
            let intruder = host.intruder_text(now);
            host.log(format!(
                "seat: enter cancelled after {} ms: vehicle {} seat {} | server: {} | our code: {} | game: doors lock status {} (then {}), trying a locked car {}, ragdoll {}, jumping {}, climbing {} | keys: {} | story script: {}",
                took,
                w.net,
                w.seat,
                server,
                ours,
                w.lock,
                lock,
                w.locked as u8,
                w.ragdoll as u8,
                w.jumping as u8,
                w.climbing as u8,
                keys,
                intruder
            ));
        }
        w.on = false;
    }
    if in_car {
        let cur = host.vehicle_using(me);
        let ek = host.keys(me).0;
        if ek && !*exit_key {
            let cur_net = net_of_local(host, seat_state, cur);
            let front = host.game_in_front() as u8;
            host.log(format!(
                "seat: F/E down while we sit in vehicle {} (game window in front {})",
                cur_net,
                front
            ));
        }
        *exit_key = ek;
        let mut open = false;
        let mut d = 0;
        while d < 4 && cur != 0 {
            if host.door_open(cur, d) == Some(true) {
                open = true;
            }
            d += 1;
        }
        if open && !out.on {
            out.on = true;
            out.veh = cur;
            out.since = now;
            let cur_net = net_of_local(host, seat_state, cur);
            host.log(format!(
                "seat: a door of vehicle {} is open while we sit (getting out?)",
                cur_net
            ));
        } else if out.on && now.wrapping_sub(out.since) > 4000 {
            let ours = match *enter_stop_by {
                Some(by) if *enter_stop_at >= out.since => by,
                _ => "nothing",
            };
            let out_net = net_of_local(host, seat_state, out.veh);
            host.log(format!(
                "seat: leave cancelled? still in vehicle {} 4 s after its door opened | our code: {}",
                out_net,
                ours
            ));
            out.on = false;
        }
    } else if out.on {
        let out_net = net_of_local(host, seat_state, out.veh);
        host.log(format!(
            "seat: got out of vehicle {} {} ms after its door opened",
            out_net,
            now.wrapping_sub(out.since)
        ));
        out.on = false;
    }
}

pub fn seat_step<H: Host>(
    host: &mut H,
    st: &mut SeatStepState,
    seat_state: &mut VehicleSeatState,
    jack_refused: &mut JackRefused,
    jack_hold: &mut JackHold,
    sender: &mut wire::RelSend,
    me: Option<u64>,
    now: u64,
) {
    if !st.srv_vehicles || host.my_id() < 0 {
        return;
    }
    let Some(me) = me else {
        return;
    };
    if st.broken {
        return;
    }
    let in_car = host.in_any_vehicle(me);
    if in_car {
        st.last_in_car = now;
    }
    let Some((v, seat)) = host.entering(me) else {
        host.log("seat: GET_VEHICLE_PED_IS_ENTERING failed; seats are not asked for".to_string());
        st.broken = true;
        return;
    };
    enter_watch(
        host,
        &mut st.watch,
        &mut st.leave,
        &mut st.flags_broken,
        &mut st.exit_key,
        &mut st.enter_stop_by,
        &mut st.enter_stop_at,
        seat_state,
        me,
        st.srv_vehicles,
        now,
        v,
        seat,
        in_car,
    );
    if seat_state.jacked.due {
        seat_state.jacked.due = false;
        let mine = host.vehicle_for(seat_state.jacked.net);
        if mine != 0 && host.in_vehicle(me, mine) {
            host.note_leaving(me, now, "seat taken");
            host.leave_vehicle(me, mine, st.jacked_leave);
            note_stop(st, "seatStep: another player took our seat", now);
            host.log(format!(
                "seat: getting out of vehicle {} (seat {} taken by #{}), flags {}",
                seat_state.jacked.net,
                seat_state.jacked.seat,
                seat_state.jacked.by,
                st.jacked_leave
            ));
        } else {
            host.log(format!(
                "seat: vehicle {}: seat {} taken by #{}, and we are not in it here",
                seat_state.jacked.net, seat_state.jacked.seat, seat_state.jacked.by
            ));
        }
    }
    if seat_state.seat_ask.refused && seat_state.seat_ask.jack {
        seat_state.seat_ask.refused = false;
        *jack_refused = JackRefused {
            veh: host.vehicle_for(seat_state.seat_ask.net),
            seat: i32::from(seat_state.seat_ask.seat),
            until: now + 5000,
        };
        *jack_hold = JackHold::default();
        host.log(format!(
            "seat: our jack of seat {} of vehicle {} was refused: the jack guard's way (a free seat)",
            seat_state.seat_ask.seat, seat_state.seat_ask.net
        ));
        return;
    }
    if seat_state.seat_ask.refused {
        seat_state.seat_ask.refused = false;
        let asked = host.vehicle_for(seat_state.seat_ask.net);
        if asked != 0 && host.in_vehicle(me, asked) {
            host.note_leaving(me, now, "seat refused");
            host.leave_vehicle(me, asked, 0);
            note_stop(st, "seatStep: the server refused the seat, we get out", now);
            host.log(format!(
                "seat: refused after we sat down: getting out of vehicle {}",
                seat_state.seat_ask.net
            ));
        } else {
            host.clear_ped_tasks(me);
            note_stop(st, "seatStep: the server refused the seat", now);
            host.log(format!(
                "seat: refused: we stop getting into vehicle {}",
                seat_state.seat_ask.net
            ));
        }
        return;
    }
    if v == 0 || !(-1..=14).contains(&seat) {
        return;
    }
    let net = net_of_local(host, seat_state, v);
    if net == 0 {
        return;
    }
    if !in_car && st.last_in_car != 0 && now.wrapping_sub(st.last_in_car) < 1500 {
        if now.wrapping_sub(st.last_note) > 2000 {
            host.log(format!(
                "seat: not asking for seat {} of vehicle {}: we just got out ({} ms ago)",
                seat,
                net,
                now.wrapping_sub(st.last_in_car)
            ));
            st.last_note = now;
        }
        return;
    }
    if net == seat_state.seat_ask.net
        && seat == i32::from(seat_state.seat_ask.seat)
        && seat_state.seat_ask.refused_at != 0
        && now.wrapping_sub(seat_state.seat_ask.refused_at) < 3000
    {
        host.clear_ped_tasks(me);
        note_stop(st, "seatStep: refused a moment ago, not tried again for 3 s", now);
        return;
    }
    if net == seat_state.seat_ask.net
        && seat == i32::from(seat_state.seat_ask.seat)
        && now.wrapping_sub(seat_state.seat_ask.at) < 5000
    {
        return;
    }
    seat_state.seat_ask = SeatAsk {
        net,
        seat: seat as i8,
        at: now,
        refused: false,
        refused_at: 0,
        jack: false,
    };
    let body = [
        (net & 0xFF) as u8,
        (net >> 8) as u8,
        (seat as i8) as u8,
        1,
    ];
    vehicle_owner::send_blob(sender, K_SEAT_REQUEST, &body);
    host.log(format!(
        "seat: asking for seat {} of vehicle {} ({})",
        seat,
        net,
        vehicle_owner::veh_info_text(net, st.srv_vehicles, &seat_state.veh_info)
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle_seat::MyVehicleRef;
    use std::collections::BTreeMap;

    struct Mock {
        my_id: i32,
        remotes: BTreeMap<u64, u16>,
        mine: BTreeMap<u16, u64>,
        exists: BTreeMap<u64, bool>,
        in_any: bool,
        in_this: bool,
        using: u64,
        entering: Option<(u64, i32)>,
        flags: Option<(bool, bool, bool, bool)>,
        locks: BTreeMap<u64, i32>,
        doors: BTreeMap<(u64, i32), bool>,
        ek: bool,
        mk: bool,
        in_front: bool,
        intruder: String,
        logs: Vec<String>,
        calls: Vec<String>,
    }

    impl Default for Mock {
        fn default() -> Self {
            Mock {
                my_id: 7,
                remotes: BTreeMap::new(),
                mine: BTreeMap::new(),
                exists: BTreeMap::new(),
                in_any: false,
                in_this: false,
                using: 0,
                entering: None,
                flags: Some((false, false, false, false)),
                locks: BTreeMap::new(),
                doors: BTreeMap::new(),
                ek: false,
                mk: false,
                in_front: true,
                intruder: "none".to_string(),
                logs: Vec::new(),
                calls: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn vehicle_for(&mut self, net: u16) -> u64 {
            self.mine.get(&net).copied().unwrap_or(0)
        }
        fn remote_vehicle_net(&mut self, v: u64) -> Option<u16> {
            self.remotes.get(&v).copied()
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            self.exists.get(&entity).copied().unwrap_or(false)
        }
        fn in_any_vehicle(&mut self, _me: u64) -> bool {
            self.in_any
        }
        fn in_vehicle(&mut self, _me: u64, _v: u64) -> bool {
            self.in_this
        }
        fn vehicle_using(&mut self, _me: u64) -> u64 {
            self.using
        }
        fn entering(&mut self, _me: u64) -> Option<(u64, i32)> {
            self.entering
        }
        fn ped_flags(&mut self, _me: u64) -> Option<(bool, bool, bool, bool)> {
            self.flags
        }
        fn lock_status(&mut self, v: u64) -> Option<i32> {
            self.locks.get(&v).copied()
        }
        fn door_open(&mut self, v: u64, door: i32) -> Option<bool> {
            self.doors.get(&(v, door)).copied()
        }
        fn keys(&mut self, _me: u64) -> (bool, bool) {
            (self.ek, self.mk)
        }
        fn game_in_front(&mut self) -> bool {
            self.in_front
        }
        fn intruder_text(&mut self, _now: u64) -> String {
            self.intruder.clone()
        }
        fn leave_vehicle(&mut self, me: u64, v: u64, flags: i32) {
            self.calls.push(format!("leave {} {} {}", me, v, flags));
        }
        fn clear_ped_tasks(&mut self, me: u64) {
            self.calls.push(format!("clear {}", me));
        }
        fn note_leaving(&mut self, me: u64, now: u64, why: &str) {
            self.calls.push(format!("leaving {} {} {}", me, now, why));
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn seat_with_net(net: u16, veh: u64) -> VehicleSeatState {
        let mut st = VehicleSeatState::default();
        st.my_vehicles.insert(
            1,
            MyVehicleRef {
                veh,
                net,
                model_sent: true,
            },
        );
        st
    }

    fn run(
        h: &mut Mock,
        st: &mut SeatStepState,
        ss: &mut VehicleSeatState,
        jr: &mut JackRefused,
        jh: &mut JackHold,
        sender: &mut wire::RelSend,
        me: Option<u64>,
        now: u64,
    ) {
        seat_step(h, st, ss, jr, jh, sender, me, now);
    }

    #[test]
    fn gate_requires_server_id_ped_and_unbroken() {
        let mut h = Mock::default();
        let mut st = SeatStepState::default();
        let mut ss = VehicleSeatState::default();
        let mut jr = JackRefused::default();
        let mut jh = JackHold::default();
        let mut sender = wire::RelSend::default();
        h.entering = Some((111, 0));
        h.locks.insert(111, 2);
        st.srv_vehicles = false;
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 10);
        assert!(h.logs.is_empty());
        st.srv_vehicles = true;
        h.my_id = -1;
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 10);
        assert!(h.logs.is_empty());
        h.my_id = 7;
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, None, 10);
        assert!(h.logs.is_empty());
        st.broken = true;
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 10);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn entering_logs_watch_tracks_keys_flags_and_got_in() {
        let mut h = Mock::default();
        let mut st = SeatStepState::default();
        let mut ss = VehicleSeatState::default();
        let mut jr = JackRefused::default();
        let mut jh = JackHold::default();
        let mut sender = wire::RelSend::default();
        h.entering = Some((111, 2));
        h.locks.insert(111, 2);
        h.flags = Some((true, false, true, false));
        h.ek = true;
        h.mk = true;
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 100);
        assert_eq!(
            h.logs,
            vec!["seat: getting into vehicle 0 seat 2 (doors lock status 2)"]
        );
        assert!(st.watch.on);
        assert_eq!(st.watch.veh, 111);
        assert_eq!(st.watch.seat, 2);
        assert_eq!(st.watch.since, 100);
        assert!(st.watch.locked && st.watch.jumping && !st.watch.ragdoll);
        assert!(st.watch.enter_key && st.watch.move_key);
        assert_eq!(st.watch.enter_key_up, 0);

        h.ek = false;
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 140);
        assert_eq!(st.watch.enter_key_up, 140);
        h.in_any = true;
        h.entering = Some((0, -3));
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 180);
        assert_eq!(
            h.logs.last().unwrap(),
            "seat: got in vehicle 0 seat 2 after 80 ms"
        );
        assert!(!st.watch.on);
        assert_eq!(st.last_in_car, 180);
    }

    #[test]
    fn flags_failure_logs_once_and_keeps_key_tracking() {
        let mut h = Mock::default();
        let mut st = SeatStepState::default();
        let mut ss = VehicleSeatState::default();
        let mut jr = JackRefused::default();
        let mut jh = JackHold::default();
        let mut sender = wire::RelSend::default();
        h.entering = Some((111, 0));
        h.locks.insert(111, 1);
        h.flags = None;
        h.mk = true;
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 10);
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 20);
        assert_eq!(
            h.logs,
            vec![
                "seat: getting into vehicle 0 seat 0 (doors lock status 1)",
                "seat: reading the ped's flags failed (guarded); the enter lines go without them"
            ]
        );
        assert!(st.flags_broken);
        assert!(st.watch.move_key);
        assert!(!st.watch.locked);
    }

    #[test]
    fn enter_cancel_reports_server_state_keys_lock_and_intruder() {
        let mut h = Mock::default();
        let mut st = SeatStepState::default();
        let mut ss = seat_with_net(30, 222);
        let mut jr = JackRefused::default();
        let mut jh = JackHold::default();
        let mut sender = wire::RelSend::default();
        h.entering = Some((222, 1));
        h.locks.insert(222, 2);
        h.flags = Some((true, false, false, true));
        h.exists.insert(222, true);
        h.ek = true;
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 100);
        h.locks.insert(222, 4);
        assert_eq!(
            h.logs[0],
            "seat: getting into vehicle 30 seat 1 (doors lock status 2)"
        );
        ss.seat_ask = SeatAsk {
            net: 30,
            seat: 1,
            at: 90,
            refused: false,
            refused_at: 0,
            jack: false,
        };
        h.ek = false;
        h.intruder = "cops".to_string();
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 120);
        h.entering = Some((0, -3));
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 160);
        assert_eq!(
            h.logs[2],
            "seat: enter cancelled after 60 ms: vehicle 30 seat 1 | server: asked; now owner ? | our code: nothing | game: doors lock status 2 (then 4), trying a locked car 1, ragdoll 0, jumping 0, climbing 1 | keys: F/E up after 20 ms, W A S D 0 | story script: cops"
        );
        assert!(!st.watch.on);
    }

    #[test]
    fn enter_cancel_reports_refusal_and_own_code_and_lock_status_unavailable() {
        let mut h = Mock::default();
        let mut st = SeatStepState::default();
        let mut ss = seat_with_net(30, 222);
        let mut jr = JackRefused::default();
        let mut jh = JackHold::default();
        let mut sender = wire::RelSend::default();
        h.remotes.insert(222, 30);
        h.entering = Some((222, 4));
        h.locks.insert(222, 3);
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 100);
        ss.seat_ask = SeatAsk {
            net: 30,
            seat: 4,
            at: 50,
            refused: false,
            refused_at: 120,
            jack: false,
        };
        st.enter_stop_by = Some("seatStep: the server refused the seat");
        st.enter_stop_at = 130;
        h.entering = None;
        h.locks.clear();
        h.entering = Some((222, 4));
        h.locks.insert(222, 3);
        h.exists.insert(222, false);
        h.entering = Some((0, -3));
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 150);
        assert!(h.logs[2].contains("vehicle 30 seat 4 | server: refused | our code: seatStep: the server refused the seat | game: doors lock status 3 (then -1)"));
        assert!(h.logs[2].contains("keys: F/E not seen down, W A S D 0"));
    }

    #[test]
    fn leave_watch_door_open_got_out_and_cancel_line() {
        let mut h = Mock::default();
        let mut st = SeatStepState::default();
        let mut ss = VehicleSeatState::default();
        let mut jr = JackRefused::default();
        let mut jh = JackHold::default();
        let mut sender = wire::RelSend::default();
        h.in_any = true;
        h.using = 333;
        ss.my_vehicles.insert(
            1,
            MyVehicleRef {
                veh: 333,
                net: 44,
                model_sent: false,
            },
        );
        h.doors.insert((333, 0), false);
        h.doors.insert((333, 1), true);
        h.entering = Some((0, -3));
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 200);
        assert!(st.leave.on);
        assert_eq!(st.leave.since, 200);
        assert_eq!(
            h.logs.last().unwrap(),
            "seat: a door of vehicle 44 is open while we sit (getting out?)"
        );

        h.in_any = false;
        h.entering = Some((0, -3));
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 920);
        assert_eq!(
            h.logs.last().unwrap(),
            "seat: got out of vehicle 44 720 ms after its door opened"
        );
        assert!(!st.leave.on);

        let mut h2 = Mock::default();
        let mut st2 = SeatStepState { enter_stop_at: 2050, ..Default::default() };
        h2.in_any = true;
        h2.using = 333;
        h2.doors.insert((333, 3), true);
        h2.entering = Some((0, -3));
        h2.mine.insert(44, 333);
        st2.enter_stop_by = Some("seatStep: the server refused the seat");
        run(&mut h2, &mut st2, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 2000);
        run(&mut h2, &mut st2, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 6001);
        assert_eq!(
            h2.logs.last().unwrap(),
            "seat: leave cancelled? still in vehicle 44 4 s after its door opened | our code: seatStep: the server refused the seat"
        );
        assert!(!st2.leave.on);
    }

    #[test]
    fn f_e_edge_in_car_logs_once_with_net_and_front() {
        let mut h = Mock::default();
        let mut st = SeatStepState::default();
        let mut ss = VehicleSeatState::default();
        let mut jr = JackRefused::default();
        let mut jh = JackHold::default();
        let mut sender = wire::RelSend::default();
        ss.my_vehicles.insert(
            1,
            MyVehicleRef {
                veh: 9,
                net: 8,
                model_sent: false,
            },
        );
        h.in_any = true;
        h.using = 9;
        h.ek = true;
        h.in_front = false;
        h.entering = Some((9, 0));
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 10);
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 11);
        let hits: Vec<&String> = h
            .logs
            .iter()
            .filter(|l| l.starts_with("seat: F/E down"))
            .collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(
            hits[0],
            "seat: F/E down while we sit in vehicle 8 (game window in front 0)"
        );
    }

    #[test]
    fn entering_guard_failure_breaks_once() {
        let mut h = Mock::default();
        let mut st = SeatStepState::default();
        let mut ss = VehicleSeatState::default();
        let mut jr = JackRefused::default();
        let mut jh = JackHold::default();
        let mut sender = wire::RelSend::default();
        h.entering = None;
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 1);
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 2);
        assert!(st.broken);
        assert_eq!(
            h.logs,
            vec!["seat: GET_VEHICLE_PED_IS_ENTERING failed; seats are not asked for"]
        );
    }

    #[test]
    fn jacked_due_leaves_when_in_vehicle_else_logs_not_in_it() {
        let mut h = Mock::default();
        let mut st = SeatStepState {
            jacked_leave: 7,
            ..Default::default()
        };
        let mut ss = VehicleSeatState::default();
        let mut jr = JackRefused::default();
        let mut jh = JackHold::default();
        let mut sender = wire::RelSend::default();
        h.entering = Some((0, -3));
        h.mine.insert(30, 555);
        h.in_any = true;
        h.using = 555;
        h.in_this = true;
        ss.my_vehicles.insert(
            1,
            MyVehicleRef {
                veh: 555,
                net: 30,
                model_sent: false,
            },
        );
        ss.jacked = crate::vehicle_seat::Jacked {
            net: 30,
            seat: 2,
            by: 12,
            due: true,
        };
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 50);
        assert!(!ss.jacked.due);
        assert_eq!(
            h.calls,
            vec!["leaving 5 50 seat taken", "leave 5 555 7"]
        );
        assert!(h.logs.contains(&"seat: getting out of vehicle 30 (seat 2 taken by #12), flags 7".to_string()));
        assert_eq!(st.enter_stop_by, Some("seatStep: another player took our seat"));
        assert_eq!(st.enter_stop_at, 50);

        ss.jacked = crate::vehicle_seat::Jacked {
            net: 31,
            seat: -1,
            by: 13,
            due: true,
        };
        h.in_this = false;
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 60);
        assert_eq!(
            h.logs.last().unwrap(),
            "seat: vehicle 31: seat -1 taken by #13, and we are not in it here"
        );
    }

    #[test]
    fn jack_refusal_sets_jack_refused_and_clears_hold() {
        let mut h = Mock::default();
        let mut st = SeatStepState::default();
        let mut ss = VehicleSeatState::default();
        let mut jr = JackRefused::default();
        let mut jh = JackHold {
            net: 30,
            seat: 2,
            victim: 12,
            until: 999,
        };
        let mut sender = wire::RelSend::default();
        h.entering = Some((0, -3));
        h.mine.insert(30, 777);
        ss.seat_ask = SeatAsk {
            net: 30,
            seat: 2,
            at: 10,
            refused: true,
            refused_at: 20,
            jack: true,
        };
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 100);
        assert!(!ss.seat_ask.refused);
        assert_eq!(
            jr,
            JackRefused {
                veh: 777,
                seat: 2,
                until: 5100
            }
        );
        assert_eq!(jh, JackHold::default());
        assert_eq!(
            h.logs.last().unwrap(),
            "seat: our jack of seat 2 of vehicle 30 was refused: the jack guard's way (a free seat)"
        );
        assert!(sender.pending.is_empty());
    }

    #[test]
    fn seat_refusal_leaves_when_seated_or_clears_tasks_otherwise() {
        let mut h = Mock::default();
        let mut st = SeatStepState::default();
        let mut ss = VehicleSeatState::default();
        let mut jr = JackRefused::default();
        let mut jh = JackHold::default();
        let mut sender = wire::RelSend::default();
        h.entering = Some((0, -3));
        h.mine.insert(30, 888);
        h.in_this = true;
        ss.seat_ask = SeatAsk {
            net: 30,
            seat: 1,
            at: 10,
            refused: true,
            refused_at: 20,
            jack: false,
        };
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 100);
        assert_eq!(h.calls[0], "leaving 5 100 seat refused");
        assert_eq!(h.calls[1], "leave 5 888 0");
        assert_eq!(
            h.logs.last().unwrap(),
            "seat: refused after we sat down: getting out of vehicle 30"
        );
        assert!(!ss.seat_ask.refused);

        h.calls.clear();
        h.in_this = false;
        ss.seat_ask = SeatAsk {
            net: 31,
            seat: 1,
            at: 10,
            refused: true,
            refused_at: 30,
            jack: false,
        };
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 110);
        assert_eq!(h.calls, vec!["clear 5"]);
        assert_eq!(
            h.logs.last().unwrap(),
            "seat: refused: we stop getting into vehicle 31"
        );
    }

    #[test]
    fn just_got_out_note_throttles_and_recent_refusal_stops_asks() {
        let mut h = Mock::default();
        let mut st = SeatStepState::default();
        let mut ss = seat_with_net(30, 222);
        let mut jr = JackRefused::default();
        let mut jh = JackHold::default();
        let mut sender = wire::RelSend::default();
        h.entering = Some((222, 0));
        h.mine.insert(30, 222);
        st.last_in_car = 5000;
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 6000);
        assert!(h.logs.last().unwrap().contains("we just got out"));
        let logs_after_first = h.logs.len();
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 6100);
        assert_eq!(h.logs.len(), logs_after_first);
        assert_eq!(h.logs.last().unwrap(), "seat: not asking for seat 0 of vehicle 30: we just got out (1000 ms ago)");

        st.last_in_car = 0;
        ss.seat_ask = SeatAsk {
            net: 30,
            seat: 0,
            at: 3000,
            refused: false,
            refused_at: 6500,
            jack: false,
        };
        h.logs.clear();
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 7000);
        assert_eq!(h.calls, vec!["clear 5"]);
        assert!(h.logs.is_empty());
        assert_eq!(
            st.enter_stop_by,
            Some("seatStep: refused a moment ago, not tried again for 3 s")
        );
        assert_eq!(st.enter_stop_at, 7000);
        assert!(sender.pending.is_empty());
    }

    #[test]
    fn seat_request_sends_exact_blob_and_dedupes_five_seconds() {
        let mut h = Mock::default();
        let mut st = SeatStepState::default();
        let mut ss = seat_with_net(0x1234, 222);
        let mut jr = JackRefused::default();
        let mut jh = JackHold::default();
        let mut sender = wire::RelSend::default();
        h.entering = Some((222, 3));
        h.mine.insert(0x1234, 222);
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 1000);
        assert_eq!(
            ss.seat_ask,
            SeatAsk {
                net: 0x1234,
                seat: 3,
                at: 1000,
                refused: false,
                refused_at: 0,
                jack: false,
            }
        );
        let items: Vec<&wire::Item> = sender.pending.values().map(|(it, _)| it).collect();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, wire::ITEM_BLOB);
        assert_eq!(items[0].blob_kind, K_SEAT_REQUEST);
        assert_eq!(items[0].data, vec![0x34, 0x12, 3, 1]);
        assert_eq!(
            h.logs.last().unwrap(),
            "seat: asking for seat 3 of vehicle 4660 (owner ?)"
        );

        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 5999);
        assert_eq!(sender.pending.len(), 1);
        assert_eq!(h.logs.len(), 2);
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 5999);
        assert_eq!(sender.pending.len(), 1);
        let data: Vec<Vec<u8>> = sender.pending.values().map(|(it, _)| it.data.clone()).collect();
        assert_eq!(data[0], vec![0x34, 0x12, 3, 1]);
    }

    #[test]
    fn net_lookup_prefers_remote_and_skips_invalid_seat_or_missing_net() {
        let mut h = Mock::default();
        let mut st = SeatStepState::default();
        let mut ss = VehicleSeatState::default();
        let mut jr = JackRefused::default();
        let mut jh = JackHold::default();
        let mut sender = wire::RelSend::default();
            h.remotes.insert(222, 99);
        h.entering = Some((222, -1));
        run(&mut h, &mut st, &mut ss, &mut jr, &mut jh, &mut sender, Some(5), 500);
        assert_eq!(ss.seat_ask.net, 99);
        assert_eq!(ss.seat_ask.seat, -1);
        assert_eq!(
            h.logs.last().unwrap(),
            "seat: asking for seat -1 of vehicle 99 (owner ?)"
        );
        let mut h2 = Mock::default();
        let mut ss2 = VehicleSeatState::default();
        let mut sender2 = wire::RelSend::default();
        h2.entering = Some((222, 15));
        run(&mut h2, &mut st, &mut ss2, &mut jr, &mut jh, &mut sender2, Some(5), 600);
        assert_eq!(ss2.seat_ask.net, 0);
        h2.entering = Some((222, 0));
        run(&mut h2, &mut st, &mut ss2, &mut jr, &mut jh, &mut sender2, Some(5), 700);
        assert_eq!(ss2.seat_ask.net, 0);
        assert!(sender2.pending.is_empty());
    }
}
