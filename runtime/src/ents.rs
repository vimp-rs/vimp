use crate::animsync::K_MIRROR_ID;
use crate::gamescripts::K_SUN;

pub const K_ENTITY_VEHICLE: u8 = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct EntRemote {
    pub id: u16,
    pub name: String,
    pub ped: u64,
    pub kind: u8,
    pub spawned: bool,
    pub owner: u16,
    pub model: u64,
    pub state: String,
    pub last_err: f32,
    pub last_data: u64,
    pub veh_net: u16,
    pub seat: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MyVehicle {
    pub veh: u64,
    pub net: u16,
    pub model: u64,
    pub handed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ents {
    pub shown: bool,
    pub ask: u64,
}

impl Ents {
    pub fn new() -> Ents {
        Ents::default()
    }
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn srv_vehicles(&mut self) -> bool;
    fn log(&mut self, line: String);
    fn chat_note(&mut self, tag: &str, text: &str, colour: i32);
    fn entity_exists(&mut self, e: u64) -> bool;
    fn entity_coords(&mut self, e: u64) -> [f32; 3];
    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool;
    fn vehicle_ped_is_using(&mut self, ped: u64) -> u64;
    fn height_above_ground(&mut self, e: u64) -> f32;
    fn remotes(&mut self) -> Vec<EntRemote>;
    fn my_vehicles(&mut self) -> Vec<MyVehicle>;
    fn veh_info_text(&mut self, net: u16) -> String;
    fn render_time(&mut self, net: u16, now: u64) -> u32;
    fn pose_at(&mut self, net: u16, t: u32) -> Option<[f32; 3]>;
    fn world_to_screen(&mut self, w: [f32; 3]) -> Option<(f32, f32)>;
    fn draw_text(&mut self, text: &str, x: f32, y: f32, size: f32, rgba: u32, align: i32);
}

pub fn ents_command(state: &mut Ents, line: &str) -> bool {
    if line != "ents" && line != "/ents" {
        return false;
    }
    state.ask = 1;
    true
}

pub fn entity_line<H: Host>(host: &mut H, rm: &EntRemote, mine: [f32; 3], now: u64) -> String {
    let t = host.render_time(rm.id, now);
    let have = host.pose_at(rm.id, t);
    let mut dist = -1.0f32;
    let mut agl = -100.0f32;
    if let Some(p) = have {
        dist = ((p[0] - mine[0]) * (p[0] - mine[0])
            + (p[1] - mine[1]) * (p[1] - mine[1])
            + (p[2] - mine[2]) * (p[2] - mine[2]))
            .sqrt();
    }
    if rm.spawned && host.entity_exists(rm.ped) {
        agl = host.height_above_ground(rm.ped);
    }
    let age: i64 = if rm.last_data != 0 {
        now.wrapping_sub(rm.last_data) as i64
    } else {
        -1
    };
    if rm.kind == K_ENTITY_VEHICLE {
        let ground = if agl > -50.0 {
            format!("{} cm above ground", (agl * 100.0) as i32)
        } else {
            "-".to_string()
        };
        let info = host.veh_info_text(rm.id);
        format!(
            "#{} car of #{}, model {:X}: {} | {:.0} m | off {:.1} m | {} | data {} ms ago | {}",
            rm.id, rm.owner, rm.model, rm.state, dist, rm.last_err, ground, age, info
        )
    } else {
        let in_car = if rm.veh_net != 0 {
            format!(" | in car #{} seat {}", rm.veh_net, rm.seat)
        } else {
            String::new()
        };
        format!(
            "#{} {}: {}{} | {:.0} m | off {:.1} m | data {} ms ago",
            rm.id, rm.name, rm.state, in_car, dist, rm.last_err, age
        )
    }
}

pub fn announce_line<H: Host>(host: &mut H, me: u64) -> String {
    let my_id = host.my_id();
    if !host.ped_in_any_vehicle(me) {
        return format!("me #{}: on foot", my_id);
    }
    let v = host.vehicle_ped_is_using(me);
    let vehicles = host.my_vehicles();
    for mv in vehicles {
        if mv.veh == v {
            let net = if mv.net != 0 {
                format!("#{} (announced)", mv.net)
            } else {
                "(no id from the server yet)".to_string()
            };
            let handed = if mv.handed { ", handed to us" } else { "" };
            let info = if mv.net != 0 {
                host.veh_info_text(mv.net)
            } else {
                "-".to_string()
            };
            return format!(
                "me #{}: in my car {}, model {:X}{} | {}",
                my_id, net, mv.model, handed, info
            );
        }
    }
    format!("me #{}: in a car not announced (not ours yet)", my_id)
}

pub fn ents_step<H: Host>(host: &mut H, state: &mut Ents, me: u64, now: u64) {
    if me == 0 {
        return;
    }
    let mine = host.entity_coords(me);
    if state.ask != 0 {
        state.ask = 0;
        state.shown = !state.shown;
        let mut lines = vec![announce_line(host, me)];
        let srv = host.srv_vehicles();
        let vehicles = host.my_vehicles();
        for mv in vehicles {
            if mv.net != 0 {
                let handed = if mv.handed { " (handed to us)" } else { "" };
                let info = host.veh_info_text(mv.net);
                let fixed = if srv { "" } else { " | this server keeps owners fixed" };
                lines.push(format!("my car #{}{}: {}{}", mv.net, handed, info, fixed));
            }
        }
        let remotes = host.remotes();
        for rm in &remotes {
            if rm.id != K_MIRROR_ID {
                lines.push(entity_line(host, rm, mine, now));
            }
        }
        if lines.len() == 1 {
            lines.push("no remote players or cars".to_string());
        }
        for l in &lines {
            host.log(format!("ents: {}", l));
            host.chat_note("ents", l, K_SUN);
        }
        let marks = if state.shown {
            "marks over remote players and cars on (ents again: off)"
        } else {
            "marks off"
        };
        host.chat_note("ents", marks, K_SUN);
    }
    if !state.shown {
        return;
    }
    let remotes = host.remotes();
    for rm in &remotes {
        if rm.id == K_MIRROR_ID {
            continue;
        }
        let t = host.render_time(rm.id, now);
        let p = match host.pose_at(rm.id, t) {
            Some(p) => p,
            None => continue,
        };
        let car = rm.kind == K_ENTITY_VEHICLE;
        let label = format!(
            "{} #{}: {}",
            if car { "CAR".to_string() } else { rm.name.clone() },
            rm.id,
            rm.state
        );
        let col: u32 = if rm.state == "made" {
            0x80FF_80FF
        } else if rm.state.starts_with("hidden") || rm.state.starts_with("failed") {
            0xFF80_80FF
        } else {
            0xFFFF_40FF
        };
        let lift = if car { 1.6 } else { 1.2 };
        if let Some((sx, sy)) = host.world_to_screen([p[0], p[1], p[2] + lift]) {
            host.draw_text(&label, sx, sy, 0.02, col, 1);
        }
        if let Some((sx, sy)) = host.world_to_screen(p) {
            host.draw_text("+", sx, sy, 0.03, col, 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    struct Mock {
        my_id: i32,
        srv: bool,
        logs: Vec<String>,
        notes: Vec<(String, String, i32)>,
        exists: BTreeSet<u64>,
        coords: BTreeMap<u64, [f32; 3]>,
        in_vehicle: bool,
        using: u64,
        heights: BTreeMap<u64, f32>,
        remotes: Vec<EntRemote>,
        vehicles: Vec<MyVehicle>,
        info: BTreeMap<u16, String>,
        poses: BTreeMap<u16, Option<[f32; 3]>>,
        screens: BTreeMap<u16, Option<(f32, f32)>>,
        draws: Vec<(String, f32, f32, f32, u32, i32)>,
        pose_calls: Vec<(u16, u32)>,
        screen_calls: Vec<[f32; 3]>,
        height_calls: Vec<u64>,
        using_calls: Vec<u64>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                my_id: 7,
                srv: true,
                logs: Vec::new(),
                notes: Vec::new(),
                exists: BTreeSet::new(),
                coords: BTreeMap::new(),
                in_vehicle: false,
                using: 0,
                heights: BTreeMap::new(),
                remotes: Vec::new(),
                vehicles: Vec::new(),
                info: BTreeMap::new(),
                poses: BTreeMap::new(),
                screens: BTreeMap::new(),
                draws: Vec::new(),
                pose_calls: Vec::new(),
                screen_calls: Vec::new(),
                height_calls: Vec::new(),
                using_calls: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn srv_vehicles(&mut self) -> bool {
            self.srv
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn chat_note(&mut self, tag: &str, text: &str, colour: i32) {
            self.notes.push((tag.to_string(), text.to_string(), colour));
        }
        fn entity_exists(&mut self, e: u64) -> bool {
            self.exists.contains(&e)
        }
        fn entity_coords(&mut self, e: u64) -> [f32; 3] {
            self.coords.get(&e).copied().unwrap_or([0.0; 3])
        }
        fn ped_in_any_vehicle(&mut self, _ped: u64) -> bool {
            self.in_vehicle
        }
        fn vehicle_ped_is_using(&mut self, ped: u64) -> u64 {
            self.using_calls.push(ped);
            self.using
        }
        fn height_above_ground(&mut self, e: u64) -> f32 {
            self.height_calls.push(e);
            self.heights.get(&e).copied().unwrap_or(0.0)
        }
        fn remotes(&mut self) -> Vec<EntRemote> {
            self.remotes.clone()
        }
        fn my_vehicles(&mut self) -> Vec<MyVehicle> {
            self.vehicles.clone()
        }
        fn veh_info_text(&mut self, net: u16) -> String {
            self.info
                .get(&net)
                .cloned()
                .unwrap_or_else(|| "owner ?".to_string())
        }
        fn render_time(&mut self, _net: u16, now: u64) -> u32 {
            now as u32
        }
        fn pose_at(&mut self, net: u16, t: u32) -> Option<[f32; 3]> {
            self.pose_calls.push((net, t));
            self.poses.get(&net).copied().flatten()
        }
        fn world_to_screen(&mut self, w: [f32; 3]) -> Option<(f32, f32)> {
            self.screen_calls.push(w);
            self.screens.get(&0).copied().flatten()
        }
        fn draw_text(&mut self, text: &str, x: f32, y: f32, size: f32, rgba: u32, align: i32) {
            self.draws
                .push((text.to_string(), x, y, size, rgba, align));
        }
    }

    fn remote(id: u16, kind: u8) -> EntRemote {
        EntRemote {
            id,
            name: format!("p{}", id),
            ped: 100 + u64::from(id),
            kind,
            spawned: true,
            owner: 0,
            model: 0,
            state: "made".to_string(),
            last_err: 0.0,
            last_data: 0,
            veh_net: 0,
            seat: 0,
        }
    }

    #[test]
    fn ents_command_only_accepts_ents_forms() {
        let mut s = Ents::new();
        assert!(!ents_command(&mut s, "ent"));
        assert!(!ents_command(&mut s, "ents "));
        assert_eq!(s.ask, 0);
        assert!(ents_command(&mut s, "ents"));
        assert_eq!(s.ask, 1);
        assert!(!s.shown);
        s.ask = 0;
        assert!(ents_command(&mut s, "/ents"));
        assert_eq!(s.ask, 1);
    }

    #[test]
    fn entity_line_vehicle_and_ped_format_with_pose_ground_and_age() {
        let mut h = Mock::new();
        let mut rm = remote(12, K_ENTITY_VEHICLE);
        rm.owner = 3;
        rm.model = 0xAB;
        rm.last_err = 2.5;
        rm.last_data = 1000;
        rm.state = "made".to_string();
        h.exists.insert(rm.ped);
        h.heights.insert(rm.ped, 1.234);
        h.poses.insert(12, Some([3.0, 4.0, 0.0]));
        h.info.insert(12, "owner #3 epoch 1".to_string());
        let line = entity_line(&mut h, &rm, [0.0, 0.0, 0.0], 2500);
        assert_eq!(
            line,
            "#12 car of #3, model AB: made | 5 m | off 2.5 m | 123 cm above ground | data 1500 ms ago | owner #3 epoch 1"
        );
        assert_eq!(h.pose_calls, vec![(12, 2500)]);

        rm.last_data = 0;
        rm.spawned = false;
        h.heights.clear();
        h.poses.insert(12, None);
        let line = entity_line(&mut h, &rm, [0.0, 0.0, 0.0], 2500);
        assert_eq!(
            line,
            "#12 car of #3, model AB: made | -1 m | off 2.5 m | - | data -1 ms ago | owner #3 epoch 1"
        );
        assert_eq!(h.height_calls, vec![112]);

        rm.spawned = true;
        h.heights.insert(rm.ped, -60.0);
        let line = entity_line(&mut h, &rm, [0.0, 0.0, 0.0], 2500);
        assert!(line.contains("| - | data -1 ms ago |"));

        rm.kind = 1;
        rm.veh_net = 9;
        rm.seat = 2;
        rm.last_err = -1.25;
        rm.last_data = 1000;
        h.poses.insert(12, Some([1.0, 2.0, 0.0]));
        let line = entity_line(&mut h, &rm, [0.0, 0.0, 0.0], 1300);
        assert_eq!(
            line,
            "#12 p12: made | in car #9 seat 2 | 2 m | off -1.2 m | data 300 ms ago"
        );
        rm.veh_net = 0;
        let line = entity_line(&mut h, &rm, [0.0, 0.0, 0.0], 1300);
        assert_eq!(
            line,
            "#12 p12: made | 2 m | off -1.2 m | data 300 ms ago"
        );
    }

    #[test]
    fn announce_line_handles_on_foot_ours_unannounced_mine_and_foreign() {
        let mut h = Mock::new();
        h.my_id = 4;
        assert_eq!(announce_line(&mut h, 50), "me #4: on foot");
        assert!(h.using_calls.is_empty());
        h.in_vehicle = true;
        h.using = 900;
        assert_eq!(
            announce_line(&mut h, 50),
            "me #4: in a car not announced (not ours yet)"
        );
        assert_eq!(h.using_calls, vec![50]);

        h.vehicles.push(MyVehicle {
            veh: 900,
            net: 11,
            model: 0x123,
            handed: true,
        });
        h.info.insert(11, "owner #4 epoch 2".to_string());
        assert_eq!(
            announce_line(&mut h, 50),
            "me #4: in my car #11 (announced), model 123, handed to us | owner #4 epoch 2"
        );

        h.vehicles[0].net = 0;
        h.vehicles[0].handed = false;
        assert_eq!(
            announce_line(&mut h, 50),
            "me #4: in my car (no id from the server yet), model 123 | -"
        );
    }

    #[test]
    fn ents_step_ignores_zero_ped_and_does_not_toggle_without_ask() {
        let mut h = Mock::new();
        let mut s = Ents::new();
        ents_step(&mut h, &mut s, 0, 100);
        assert!(!s.shown);
        s.shown = true;
        h.remotes.push(remote(3, 1));
        h.poses.insert(3, Some([1.0, 2.0, 3.0]));
        ents_step(&mut h, &mut s, 50, 100);
        assert!(s.shown);
        assert!(h.logs.is_empty());
        assert!(h.draws.is_empty());
        assert_eq!(h.pose_calls, vec![(3, 100)]);
    }

    #[test]
    fn ents_step_toggles_on_and_lists_announce_vehicles_remotes_and_notes() {
        let mut h = Mock::new();
        h.my_id = 7;
        h.srv = false;
        h.coords.insert(50, [10.0, 20.0, 30.0]);
        h.remotes.push(remote(K_MIRROR_ID, 1));
        let mut car = remote(2, K_ENTITY_VEHICLE);
        car.ped = 60;
        car.owner = 5;
        car.model = 0xABC;
        car.last_data = 900;
        car.last_err = 1.5;
        h.exists.insert(60);
        h.poses.insert(2, Some([13.0, 24.0, 30.0]));
        h.info.insert(2, "owner #5 epoch 1".to_string());
        h.remotes.push(car);
        h.vehicles.push(MyVehicle {
            veh: 900,
            net: 0,
            model: 0x77,
            handed: false,
        });
        h.vehicles.push(MyVehicle {
            veh: 901,
            net: 8,
            model: 0x88,
            handed: true,
        });
        let mut s = Ents::new();
        assert!(ents_command(&mut s, "ents"));
        ents_step(&mut h, &mut s, 50, 1000);
        assert!(s.shown);
        assert_eq!(s.ask, 0);
        assert_eq!(
            h.logs,
            vec![
                "ents: me #7: on foot",
                "ents: my car #8 (handed to us): owner ? | this server keeps owners fixed",
                "ents: #2 car of #5, model ABC: made | 5 m | off 1.5 m | 0 cm above ground | data 100 ms ago | owner #5 epoch 1",
            ]
        );
        assert_eq!(h.notes.len(), 4);
        assert_eq!(
            h.notes[0],
            ("ents".to_string(), "me #7: on foot".to_string(), K_SUN)
        );
        assert_eq!(
            h.notes[3],
            (
                "ents".to_string(),
                "marks over remote players and cars on (ents again: off)".to_string(),
                K_SUN
            )
        );
        assert!(h.draws.is_empty());

        s.ask = 1;
        h.remotes.clear();
        h.vehicles.clear();
        h.logs.clear();
        h.notes.clear();
        ents_step(&mut h, &mut s, 50, 1000);
        assert!(!s.shown);
        assert_eq!(
            h.logs,
            vec!["ents: me #7: on foot", "ents: no remote players or cars"]
        );
        assert_eq!(h.notes.last().unwrap().1, "marks off");
        assert!(h.draws.is_empty());
    }

    #[test]
    fn ents_step_draws_labels_and_crosses_with_state_colours() {
        let mut h = Mock::new();
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        let mut made = remote(3, 1);
        made.name = "alice".to_string();
        made.state = "made".to_string();
        let mut car = remote(4, K_ENTITY_VEHICLE);
        car.ped = 104;
        car.state = "hidden" .to_string();
        let mut failed = remote(5, 1);
        failed.state = "failed: x".to_string();
        let mut other = remote(6, 1);
        other.state = "spawning".to_string();
        for id in [3, 4, 5, 6] {
            h.poses.insert(id, Some([1.0, 2.0, 3.0]));
        }
        h.poses.insert(K_MIRROR_ID, Some([9.0, 9.0, 9.0]));
        h.remotes.push(made);
        h.remotes.push(car);
        h.remotes.push(failed);
        h.remotes.push(other);
        h.remotes.push(remote(K_MIRROR_ID, 1));
        h.screens.insert(0, Some((100.0, 200.0)));
        let mut s = Ents::new();
        s.shown = true;
        ents_step(&mut h, &mut s, 50, 100);
        assert_eq!(
            h.pose_calls,
            vec![(3, 100), (4, 100), (5, 100), (6, 100)]
        );
        assert_eq!(
            h.draws,
            vec![
                (
                    "alice #3: made".to_string(),
                    100.0,
                    200.0,
                    0.02,
                    0x80FF_80FF,
                    1
                ),
                ("+".to_string(), 100.0, 200.0, 0.03, 0x80FF_80FF, 1),
                (
                    "CAR #4: hidden".to_string(),
                    100.0,
                    200.0,
                    0.02,
                    0xFF80_80FF,
                    1
                ),
                ("+".to_string(), 100.0, 200.0, 0.03, 0xFF80_80FF, 1),
                (
                    "p5 #5: failed: x".to_string(),
                    100.0,
                    200.0,
                    0.02,
                    0xFF80_80FF,
                    1
                ),
                ("+".to_string(), 100.0, 200.0, 0.03, 0xFF80_80FF, 1),
                (
                    "p6 #6: spawning".to_string(),
                    100.0,
                    200.0,
                    0.02,
                    0xFFFF_40FF,
                    1
                ),
                ("+".to_string(), 100.0, 200.0, 0.03, 0xFFFF_40FF, 1),
            ]
        );
        assert!(h.screen_calls.contains(&[1.0, 2.0, 4.6]));
        assert!(h.screen_calls.contains(&[1.0, 2.0, 4.2]));
        assert!(h.screen_calls.contains(&[1.0, 2.0, 3.0]));

        h.draws.clear();
        h.pose_calls.clear();
        h.poses.insert(3, None);
        h.screens.insert(0, None);
        ents_step(&mut h, &mut s, 50, 100);
        assert_eq!(h.pose_calls, vec![(3, 100), (4, 100), (5, 100), (6, 100)]);
        assert!(h.draws.is_empty());
    }
}
