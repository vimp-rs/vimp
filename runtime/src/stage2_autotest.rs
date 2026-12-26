use crate::entity_mem;
use crate::remote_state::{self, MirrorStats};
use crate::ridesync::F_JUMP;

pub const K_MIRROR_ID: u16 = 0xFFFF;
pub const K_VK_SPACE: u16 = 0x20;
pub const K_VK_TAB: u16 = 0x09;
pub const K_VK_F: u16 = b'F' as u16;
pub const K_VK_B: u16 = b'B' as u16;
pub const K_VK_W: u16 = b'W' as u16;
pub const K_VK_Z: u16 = b'Z' as u16;
pub const K_VK_X: u16 = b'X' as u16;
pub const K_CAR_MODELS: [u64; 4] = [
    0xAB8A9425D879B1C4,
    0xC90B5928E300DA7F,
    0x6CA96923A869BA29,
    0xC6046E50D9AAB079,
];
pub const K_READY_WAIT_MS: u64 = 10000;
pub const K_TELEPORT_WAIT_MS: u64 = 1000;
pub const K_TELEPORT_TRIES_MAX: i32 = 8;
pub const K_TELEPORT_SETTLE_MS: u64 = 3000;
pub const K_WALK_ORDER_MS: u64 = 250;
pub const K_SETTLE_MS: u64 = 1600;
pub const K_RAD_TO_DEG: f32 = 57.29578;
pub const K_ENTER_WAY_COUNT: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtPart {
    pub name: &'static str,
    pub ms: u32,
    pub gait: i32,
    pub route: i32,
    pub jumps: i32,
    pub keys: i32,
}

const fn ap(name: &'static str, ms: u32, gait: i32, route: i32, jumps: i32, keys: i32) -> AtPart {
    AtPart {
        name,
        ms,
        gait,
        route,
        jumps,
        keys,
    }
}

pub const K_PARTS: [AtPart; 9] = [
    ap("still", 6000, 0, 0, 0, 0),
    ap("standing jumps", 14000, 0, 0, 4, 0),
    ap("walk (square)", 22000, 1, 1, 0, 0),
    ap("run zigzag", 26000, 2, 2, 0, 0),
    ap("keyboard: run and jump", 10000, 0, 0, 3, 1),
    ap("sprint ida y vuelta", 22000, 3, 3, 0, 0),
    ap("teclado: sprint y saltar", 8000, 0, 0, 2, 2),
    ap("walk (square) again", 16000, 1, 1, 0, 0),
    ap("final stand", 6000, 0, 0, 0, 0),
];

pub const K_CAR_PARTS: [AtPart; 5] = [
    ap("still", 6000, 0, 0, 0, 0),
    ap("enter the car", 15000, 0, 5, 0, 0),
    ap("drive", 35000, 0, 6, 0, 0),
    ap("leave the car", 10000, 0, 7, 0, 0),
    ap("final stand", 6000, 0, 0, 0, 0),
];

pub const K_WEAPON_PARTS: [AtPart; 8] = [
    ap("still", 6000, 0, 0, 0, 0),
    ap("weapon wheel", 4000, 0, 0, 0, 3),
    ap("aim and shoot", 8000, 0, 0, 0, 4),
    ap("weapon wheel 2", 4000, 0, 0, 0, 3),
    ap("aim and shoot 2", 8000, 0, 0, 0, 4),
    ap("weapon wheel 3", 4000, 0, 0, 0, 3),
    ap("aim and shoot 3", 8000, 0, 0, 0, 4),
    ap("final stand", 6000, 0, 0, 0, 0),
];

pub const K_TP_PARTS: [AtPart; 5] = [
    ap("still", 6000, 0, 0, 0, 0),
    ap("walk and jump 20 m", 40000, 1, 1, 0, 5),
    ap("run and jump 20 m", 40000, 2, 2, 0, 5),
    ap("sprint and jump 20 m", 30000, 3, 3, 0, 5),
    ap("final stand", 6000, 0, 0, 0, 0),
];

pub const K_VISTA_PARTS: [AtPart; 10] = [
    ap("still", 4000, 0, 0, 0, 0),
    ap("walk (8 m square)", 20000, 1, 1, 0, 0),
    ap("run (7 m circle)", 20000, 2, 8, 0, 0),
    ap("zigzag corriendo", 16000, 2, 9, 0, 0),
    ap("sprint ida y vuelta 18 m", 16000, 3, 10, 0, 0),
    ap("parar y partir", 20000, 2, 10, 0, 6),
    ap("giros cerrados (sprint, 4 m)", 16000, 3, 11, 0, 0),
    ap("standing jumps", 12000, 0, 0, 4, 0),
    ap("running jumps (circle)", 20000, 2, 8, 4, 0),
    ap("final stand", 4000, 0, 0, 0, 0),
];

pub const K_BUMP_PARTS: [AtPart; 8] = [
    ap("still", 6000, 0, 0, 0, 0),
    ap("bump walking", 40000, 1, 4, 0, 0),
    ap("bump running", 40000, 2, 4, 0, 0),
    ap("chocar sprint", 40000, 3, 4, 0, 0),
    ap("saltar caminando", 30000, 1, 1, 8, 0),
    ap("saltar corriendo", 30000, 2, 2, 8, 0),
    ap("bump and jump", 30000, 2, 4, 8, 0),
    ap("final stand", 6000, 0, 0, 0, 0),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnterWay {
    pub name: &'static str,
    pub tries: i32,
    pub key: bool,
    pub phone_off: bool,
    pub kill_ms: i32,
    pub hold_ms: i32,
}

pub const K_ENTER_WAYS: [EnterWay; K_ENTER_WAY_COUNT] = [
    EnterWay {
        name: "task, story script every 1000 ms",
        tries: 4,
        key: false,
        phone_off: true,
        kill_ms: 1000,
        hold_ms: 0,
    },
    EnterWay {
        name: "F 120 ms, phone blocked, story script every 1000 ms",
        tries: 6,
        key: true,
        phone_off: true,
        kill_ms: 1000,
        hold_ms: 120,
    },
    EnterWay {
        name: "F 120 ms, phone free, story script every 1000 ms",
        tries: 6,
        key: true,
        phone_off: false,
        kill_ms: 1000,
        hold_ms: 120,
    },
    EnterWay {
        name: "F 120 ms, phone blocked, story script every frame",
        tries: 6,
        key: true,
        phone_off: true,
        kill_ms: 0,
        hold_ms: 120,
    },
    EnterWay {
        name: "task, story script every frame",
        tries: 4,
        key: false,
        phone_off: true,
        kill_ms: 0,
        hold_ms: 0,
    },
    EnterWay {
        name: "F 120 ms, phone free, story script every frame",
        tries: 4,
        key: true,
        phone_off: false,
        kill_ms: 0,
        hold_ms: 120,
    },
    EnterWay {
        name: "F held 1500 ms, phone blocked, story script every frame",
        tries: 4,
        key: true,
        phone_off: true,
        kill_ms: 0,
        hold_ms: 1500,
    },
];

#[derive(Debug, Clone, PartialEq)]
pub struct AutotestConfig {
    pub vista: bool,
    pub autotest_tp: bool,
    pub autotest_weapon: bool,
    pub autotest_car: bool,
    pub autotest_bump: bool,
    pub autotest_enter: bool,
    pub autotest_sweep: bool,
    pub sweep_node: bool,
    pub mirror: bool,
    pub autotest_teleport: bool,
    pub autotest_at: [f32; 4],
    pub jump_mode: i32,
    pub car_try: String,
    pub car_ray_flags: i32,
    pub top_cam: f32,
}

impl Default for AutotestConfig {
    fn default() -> Self {
        AutotestConfig {
            vista: false,
            autotest_tp: false,
            autotest_weapon: false,
            autotest_car: false,
            autotest_bump: false,
            autotest_enter: false,
            autotest_sweep: false,
            sweep_node: true,
            mirror: false,
            autotest_teleport: true,
            autotest_at: [-2283.9, -5936.5, 2.9, 0.0],
            jump_mode: 23,
            car_try: "last".to_string(),
            car_ray_flags: 2,
            top_cam: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Autotest {
    pub part: i32,
    pub part_start: u64,
    pub last_order: u64,
    pub ready_since: u64,
    pub start: [f32; 3],
    pub fwd: [f32; 2],
    pub right: [f32; 2],
    pub origin: [f32; 3],
    pub wp: i32,
    pub jumps_done: i32,
    pub local_jumps: i32,
    pub jump_key_at: u64,
    pub moved: f32,
    pub last: [f32; 3],
    pub key_down: bool,
    pub key_vk: u16,
    pub held: i32,
    pub wheel_turn: i32,
    pub key_up_at: u64,
    pub settle_until: u64,
    pub issued0: i32,
    pub skipped0: i32,
    pub car: u64,
    pub car_ordered: bool,
    pub ray_dir: i32,
    pub ray_handle: i32,
    pub tp_done: i32,
    pub ray_logged: bool,
    pub base: MirrorStats,
    pub done: bool,
    pub last_local_jump_seen: u64,
    pub tp_last_try: u64,
    pub tp_tries: i32,
    pub put_in: bool,
    pub last_near: u64,
}

impl Default for Autotest {
    fn default() -> Self {
        Autotest {
            part: -1,
            part_start: 0,
            last_order: 0,
            ready_since: 0,
            start: [0.0; 3],
            fwd: [0.0, 1.0],
            right: [1.0, 0.0],
            origin: [0.0; 3],
            wp: 0,
            jumps_done: 0,
            local_jumps: 0,
            jump_key_at: 0,
            moved: 0.0,
            last: [0.0; 3],
            key_down: false,
            key_vk: K_VK_B,
            held: 0,
            wheel_turn: 0,
            key_up_at: 0,
            settle_until: 0,
            issued0: 0,
            skipped0: 0,
            car: 0,
            car_ordered: false,
            ray_dir: 8,
            ray_handle: 0,
            tp_done: 0,
            ray_logged: false,
            base: MirrorStats::default(),
            done: false,
            last_local_jump_seen: 0,
            tp_last_try: 0,
            tp_tries: 0,
            put_in: false,
            last_near: 0,
        }
    }
}

impl Autotest {
    pub fn new() -> Autotest {
        Autotest::default()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnterTest {
    pub phase: i32,
    pub way: i32,
    pub try_n: i32,
    pub until: u64,
    pub since: u64,
    pub try_at: u64,
    pub ok: [i32; K_ENTER_WAY_COUNT],
    pub n: [i32; K_ENTER_WAY_COUNT],
    pub phone_was: bool,
}

impl Default for EnterTest {
    fn default() -> Self {
        EnterTest {
            phase: 0,
            way: 0,
            try_n: 0,
            until: 0,
            since: 0,
            try_at: 0,
            ok: [0; K_ENTER_WAY_COUNT],
            n: [0; K_ENTER_WAY_COUNT],
            phone_was: true,
        }
    }
}

impl EnterTest {
    pub fn new() -> EnterTest {
        EnterTest::default()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sweep {
    pub point: i32,
    pub phase: i32,
    pub dir: i32,
    pub handle: i32,
    pub enter_tries: i32,
    pub until: u64,
    pub hit: [f32; 3],
    pub node_logged: bool,
    pub result_logged: bool,
    pub since: u64,
}

impl Default for Sweep {
    fn default() -> Self {
        Sweep {
            point: -1,
            phase: 0,
            dir: 0,
            handle: 0,
            enter_tries: 0,
            until: 0,
            hit: [0.0; 3],
            node_logged: false,
            result_logged: false,
            since: 0,
        }
    }
}

impl Sweep {
    pub fn new() -> Sweep {
        Sweep::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeHit {
    pub status: i32,
    pub hit: bool,
    pub end: [f32; 3],
    pub entity: u64,
}

impl Default for ShapeHit {
    fn default() -> Self {
        ShapeHit {
            status: 0,
            hit: false,
            end: [0.0; 3],
            entity: 0,
        }
    }
}

pub trait Host {
    fn log(&mut self, line: String);
    fn game_in_front(&mut self) -> bool;
    fn key(&mut self, down: bool, vk: u16);
    fn mouse(&mut self, dx: i32, dy: i32);
    fn entity_coords(&mut self, ent: u64) -> [f32; 3];
    fn entity_heading(&mut self, ent: u64) -> f32;
    fn in_any_vehicle(&mut self, me: u64) -> bool;
    fn mirror_spawned(&mut self) -> bool;
    fn mirror_ped(&mut self) -> Option<u64>;
    fn mirror_issued(&mut self) -> i32;
    fn mirror_skipped(&mut self) -> i32;
    fn jump_summary(&mut self) -> String;
    fn total_stats(&mut self) -> MirrorStats;
    fn reset_total_stats(&mut self);
    fn local_flags(&mut self) -> u8;
    fn clear_ped_tasks(&mut self, me: u64);
    fn task_stand_still(&mut self, me: u64, ms: i32);
    fn task_go_to_coord_any_means(&mut self, me: u64, to: [f32; 3], gait: f32);
    fn task_jump(&mut self, me: u64);
    fn active_tasks(&mut self, me: u64) -> String;
    fn set_entity_coords_no_offset(&mut self, me: u64, to: [f32; 3]);
    fn set_entity_heading(&mut self, me: u64, heading: f32);
    fn start_player_teleport(&mut self, to: [f32; 3], heading: f32);
    fn get_vehicle_ped_is_using(&mut self, me: u64) -> u64;
    fn entity_exists(&mut self, ent: u64) -> bool;
    fn is_entity_a_vehicle(&mut self, ent: u64) -> bool;
    fn vehicle_model(&mut self, veh: u64) -> u64;
    fn entity_model_of(&mut self, ent: u64) -> u64;
    fn last_vehicle(&mut self, b: bool) -> u64;
    fn spawn_vehicle(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64);
    fn set_entity_as_mission_entity(&mut self, ent: u64);
    fn set_vehicle_doors_locked(&mut self, veh: u64, lock: i32);
    fn task_enter_vehicle(
        &mut self,
        me: u64,
        veh: u64,
        timeout: i32,
        seat: i32,
        speed: f32,
        flag: i32,
    );
    fn task_leave_any_vehicle(&mut self, me: u64);
    fn set_ped_into_vehicle(&mut self, me: u64, veh: u64, seat: i32);
    fn task_vehicle_drive_to_coord(
        &mut self,
        me: u64,
        veh: u64,
        to: [f32; 3],
        speed: f32,
        flags: i32,
    );
    fn resolve_entity(&mut self, ent: u64) -> u64;
    fn scan_for_key(&mut self, e: u64, key: u64, what: &str);
    fn pool_models(&mut self, ty: i32, max_slots: i32) -> entity_mem::PoolScan;
    fn model_is_vehicle(&mut self, model: u64) -> bool;
    fn append_car_file(&mut self, line: String);
    fn vehicle_node_with_heading(&mut self, want: [f32; 3]) -> (bool, [f32; 3], f32);
    fn start_shape_test_capsule(
        &mut self,
        from: [f32; 3],
        to: [f32; 3],
        radius: f32,
        flags: i32,
        me: u64,
    ) -> i32;
    fn shape_test_result(&mut self, handle: i32) -> ShapeHit;
    fn phone_off(&mut self) -> bool;
    fn set_phone_off(&mut self, off: bool);
    fn set_kill_ms(&mut self, ms: i32);
    fn request_car(&mut self, model: u64);
}

pub fn at_parts(cfg: &AutotestConfig) -> &'static [AtPart] {
    if cfg.vista {
        &K_VISTA_PARTS
    } else if cfg.autotest_tp {
        &K_TP_PARTS
    } else if cfg.autotest_weapon {
        &K_WEAPON_PARTS
    } else if cfg.autotest_car {
        &K_CAR_PARTS
    } else if cfg.autotest_bump {
        &K_BUMP_PARTS
    } else {
        &K_PARTS
    }
}

pub fn at_point(route: i32, wp: i32, st: &Autotest) -> [f32; 3] {
    let mut f = 0.0f32;
    let mut rt = 0.0f32;
    if route == 1 {
        const SQ: [[f32; 2]; 4] = [[8.0, 0.0], [8.0, 8.0], [0.0, 8.0], [0.0, 0.0]];
        let p = SQ[(wp % 4) as usize];
        f = p[0];
        rt = p[1];
    } else if route == 2 {
        let k = wp % 12;
        let leg = if k < 6 { k + 1 } else { 12 - k };
        f = 6.0 * leg as f32;
        rt = if wp % 2 != 0 { 4.0 } else { -4.0 };
    } else if route == 3 {
        f = if wp % 2 != 0 { 0.0 } else { 30.0 };
    } else if route == 8 {
        let a = (wp % 12) as f32 * 0.5235988f32;
        f = 8.0 + 7.0 * a.cos();
        rt = 7.0 * a.sin();
    } else if route == 9 {
        let k = wp % 10;
        let leg = if k < 5 { k + 1 } else { 10 - k };
        f = 4.0 * leg as f32;
        rt = if wp % 2 != 0 { 3.0 } else { -3.0 };
    } else if route == 10 {
        f = if wp % 2 != 0 { 0.0 } else { 18.0 };
    } else if route == 11 {
        const SQ: [[f32; 2]; 4] = [[4.0, 0.0], [4.0, 4.0], [0.0, 4.0], [0.0, 0.0]];
        let p = SQ[(wp % 4) as usize];
        f = 6.0 + p[0];
        rt = p[1] - 2.0;
    }
    [
        st.start[0] + st.fwd[0] * f + st.right[0] * rt,
        st.start[1] + st.fwd[1] * f + st.right[1] * rt,
        st.start[2],
    ]
}

pub fn at_part_report<H: Host>(host: &mut H, st: &mut Autotest, pt: &AtPart, now: u64) {
    let m = host.total_stats();
    let b = &st.base;
    let n = m.n - b.n;
    let lag_n = m.lag_n - b.lag_n;
    let ws = m.want_speed_sum - b.want_speed_sum;
    let ps = m.speed_sum - b.speed_sum;
    let err = if n != 0 {
        (m.err_sum - b.err_sum) / n as f64
    } else {
        0.0
    };
    let lag = if lag_n != 0 {
        (m.lag_sum - b.lag_sum) / lag_n as f64
    } else {
        0.0
    };
    let line = format!(
        "autotest: part '{}' ({}, {:.0} s): we moved {:.0} m, jumped {} of {} | mirror off avg {:.2} m (max {:.2} in the run so far), along the motion {:+.2} m, speed {:.0}% of ours ({:.1} m/s), gait matches {}% (by speed {}%), placed {} | gaits by speed (asked: still/walk/run/sprint) {} | orders {} given {} held | car: our frames in it {}, mirror in the same seat {}%, car copy off avg {:.2} m | weapon: changes {}, aimed {} frames, shots ours {} mirror {}, aim facing off {:.0} deg ({} frames) | jumps:{}",
        pt.name,
        "lead",
        now.wrapping_sub(st.part_start) as f64 / 1000.0,
        st.moved,
        st.local_jumps,
        pt.jumps,
        err,
        m.err_max,
        lag,
        if ws > 0.0 { ps * 100.0 / ws } else { 0.0 },
        if lag_n != 0 { ws / lag_n as f64 } else { 0.0 },
        if n != 0 {
            (m.gait_match - b.gait_match) * 100 / n
        } else {
            0
        },
        if n != 0 {
            (m.gait_speed_match - b.gait_speed_match) * 100 / n
        } else {
            0
        },
        m.placed - b.placed,
        remote_state::gait_matrix(&m, Some(b), true),
        host.mirror_issued() - st.issued0,
        host.mirror_skipped() - st.skipped0,
        m.veh_frames - b.veh_frames,
        if m.veh_frames > b.veh_frames {
            (m.veh_match - b.veh_match) * 100 / (m.veh_frames - b.veh_frames)
        } else {
            0
        },
        if m.car_n > b.car_n {
            (m.car_err_sum - b.car_err_sum) / (m.car_n - b.car_n) as f64
        } else {
            0.0
        },
        m.weapon_changes - b.weapon_changes,
        m.aim_frames - b.aim_frames,
        m.shots_out - b.shots_out,
        m.shots_in - b.shots_in,
        if m.aim_n > b.aim_n {
            (m.aim_err_sum - b.aim_err_sum) / (m.aim_n - b.aim_n) as f64
        } else {
            0.0
        },
        m.aim_n - b.aim_n,
        host.jump_summary()
    );
    host.log(line);
    st.issued0 = host.mirror_issued();
    st.skipped0 = host.mirror_skipped();
}

fn sweep_done<H: Host>(host: &mut H, st: &mut Autotest, why: &str) {
    host.log(format!("autotest: sweep: {}", why));
    host.log(
        "autotest: done | whole run: mirror off avg 0.00 m, max 0.00 m, along the motion +0.00 m, placed 0 | jumps:"
            .to_string(),
    );
    st.done = true;
}

pub fn sweep_step<H: Host>(
    host: &mut H,
    sw: &mut Sweep,
    st: &mut Autotest,
    sweep_node: bool,
    me: u64,
    now: u64,
) {
    if now < sw.until {
        return;
    }
    let at = host.entity_coords(me);
    if sw.point < 0 {
        sw.point = 0;
        sw.phase = 0;
        host.log("autotest: sweep: starting (24 points around Jason's house)".to_string());
    }
    if sw.phase == 0 {
        if sw.point >= 24 {
            sweep_done(host, st, "no car found at 24 points");
            return;
        }
        let rr = 100.0f32 * (1 + sw.point / 8) as f32;
        let a = (sw.point % 8) as f32 * 0.785398f32;
        let mut want = [
            -2350.0 + a.cos() * rr,
            -5523.0 + a.sin() * rr,
            10.0,
        ];
        if sweep_node {
            if !sw.node_logged {
                host.log("autotest: sweep: calling GET_CLOSEST_VEHICLE_NODE_WITH_HEADING".to_string());
            }
            let (ok, node, _hdg) = host.vehicle_node_with_heading(want);
            if !sw.node_logged {
                host.log(format!(
                    "autotest: sweep: it returned {}, node {:.1} {:.1} {:.1}",
                    ok as i32, node[0], node[1], node[2]
                ));
            }
            sw.node_logged = true;
            let dist = ((node[0] - want[0]).powi(2) + (node[1] - want[1]).powi(2)).sqrt();
            if ok && node[0].is_finite() && node[1].is_finite() && node[2].is_finite() && dist < 150.0 && (node[0] != 0.0 || node[1] != 0.0) {
                want = [node[0], node[1], node[2] + 1.0];
            }
        }
        host.log(format!(
            "autotest: sweep: point {} at {:.1} {:.1} {:.1}",
            sw.point, want[0], want[1], want[2]
        ));
        host.start_player_teleport(want, 0.0);
        sw.phase = 1;
        sw.dir = 0;
        sw.handle = 0;
        sw.until = now + 6000;
        return;
    }
    if sw.phase == 1 {
        if sw.dir >= 36 {
            sw.point += 1;
            sw.phase = 0;
            return;
        }
        if sw.handle == 0 {
            let a = sw.dir as f32 * 0.174533f32;
            let from = [at[0], at[1], at[2] + 0.2];
            let to = [
                at[0] + a.cos() * 80.0,
                at[1] + a.sin() * 80.0,
                at[2] + 0.2,
            ];
            sw.handle = host.start_shape_test_capsule(from, to, 1.0, 2, me);
            if sw.handle == 0 {
                sw.dir += 1;
            }
            return;
        }
        let r = host.shape_test_result(sw.handle);
        if r.status == 1 {
            return;
        }
        sw.handle = 0;
        if r.hit {
            sw.hit = r.end;
            let d = ((sw.hit[0] - at[0]).powi(2) + (sw.hit[1] - at[1]).powi(2)).sqrt();
            host.log(format!(
                "autotest: sweep: point {} direction {}: a vehicle at {:.1} {:.1} {:.1} ({:.0} m)",
                sw.point, sw.dir, sw.hit[0], sw.hit[1], sw.hit[2], d
            ));
            let dx = sw.hit[0] - at[0];
            let dy = sw.hit[1] - at[1];
            let d = (dx * dx + dy * dy).sqrt();
            let to = [
                sw.hit[0] - dx / d * 2.0,
                sw.hit[1] - dy / d * 2.0,
                at[2] + 0.5,
            ];
            host.start_player_teleport(to, (-dx).atan2(dy));
            sw.phase = 2;
            sw.enter_tries = 0;
            sw.until = now + 2500;
            return;
        }
        sw.dir += 1;
        return;
    }
    if sw.phase == 2 {
        if host.in_any_vehicle(me) {
            let veh = host.get_vehicle_ped_is_using(me);
            let model = if veh != 0 { host.vehicle_model(veh) } else { 0 };
            host.log(format!(
                "autotest: sweep: in a vehicle, model 0x{:016X}, at {:.1} {:.1} {:.1}",
                model, at[0], at[1], at[2]
            ));
            host.append_car_file(format!("0x{:016X} {:.1} {:.1} {:.1}", model, at[0], at[1], at[2]));
            if model != 0 {
                host.task_leave_any_vehicle(me);
                sw.phase = 3;
                sw.until = now + 4000;
                return;
            }
        }
        let t = sw.enter_tries;
        sw.enter_tries += 1;
        if t < 3 {
            if host.game_in_front() {
                host.key(true, K_VK_F);
                st.key_vk = K_VK_F;
                st.key_down = true;
                st.key_up_at = now + 200;
            }
            host.log(format!("autotest: sweep: pressing F (try {})", sw.enter_tries));
            sw.until = now + 4000;
            return;
        }
        host.log("autotest: sweep: did not get in; next directions".to_string());
        sw.phase = 1;
        sw.dir += 1;
        return;
    }
    if sw.phase == 3 {
        sweep_done(host, st, "found a car model");
    }
}

pub fn enter_test_step<H: Host>(
    host: &mut H,
    et: &mut EnterTest,
    st: &mut Autotest,
    me: u64,
    now: u64,
) {
    if et.since == 0 {
        et.since = now;
        et.phone_was = host.phone_off();
    }
    if now < et.until {
        return;
    }
    let in_car = host.in_any_vehicle(me);
    match et.phase {
        0 => {
            if now.wrapping_sub(et.since) < 25000 {
                return;
            }
            let front = host.game_in_front() as i32;
            host.log(format!(
                "entertest: starting (game window in front: {}): making a car",
                front
            ));
            host.request_car(K_CAR_MODELS[0]);
            et.phase = 1;
            et.until = now + 1000;
            et.try_at = now;
        }
        1 => {
            if !in_car {
                if now.wrapping_sub(et.try_at) > 90000 {
                    host.log("entertest: no car in 90 s; stopped".to_string());
                    host.log("autotest: done | whole run: mirror off avg 0.00 m, max 0.00 m, along the motion +0.00 m, placed 0 | jumps:".to_string());
                    st.done = true;
                }
                return;
            }
            st.car = host.get_vehicle_ped_is_using(me);
            host.log("entertest: in the car; getting out in 3 s".to_string());
            et.phase = 2;
            et.until = now + 3000;
        }
        2 => {
            if in_car {
                host.task_leave_any_vehicle(me);
                et.until = now + 4000;
                return;
            }
            et.phase = 3;
            et.until = now + 4000;
        }
        3 => {
            while et.way < K_ENTER_WAY_COUNT as i32
                && et.try_n >= K_ENTER_WAYS[et.way as usize].tries
            {
                let w = &K_ENTER_WAYS[et.way as usize];
                host.log(format!(
                    "entertest: way '{}': got in {} of {}",
                    w.name, et.ok[et.way as usize], et.n[et.way as usize]
                ));
                et.way += 1;
                et.try_n = 0;
            }
            if et.way >= K_ENTER_WAY_COUNT as i32 {
                host.set_phone_off(et.phone_was);
                let mut all = String::new();
                for k in 0..K_ENTER_WAY_COUNT {
                    all.push_str(&format!(
                        " | {}: {}/{}",
                        K_ENTER_WAYS[k].name, et.ok[k], et.n[k]
                    ));
                }
                host.log(format!("entertest: done{}", all));
                host.log("autotest: done | whole run: mirror off avg 0.00 m, max 0.00 m, along the motion +0.00 m, placed 0 | jumps:".to_string());
                st.done = true;
                return;
            }
            if st.car == 0 || !host.entity_exists(st.car) {
                host.log("entertest: the car is gone; stopped".to_string());
                st.done = true;
                return;
            }
            let w = K_ENTER_WAYS[et.way as usize].clone();
            host.set_phone_off(w.phone_off);
            host.set_kill_ms(w.kill_ms);
            let at = host.entity_coords(me);
            let c = host.entity_coords(st.car);
            et.try_n += 1;
            et.n[et.way as usize] += 1;
            et.try_at = now;
            let dist = ((at[0] - c[0]).powi(2) + (at[1] - c[1]).powi(2)).sqrt();
            let front = host.game_in_front() as i32;
            host.log(format!(
                "entertest: way '{}' try {}: {:.1} m from the car, window in front {}",
                w.name, et.try_n, dist, front
            ));
            if !w.key {
                host.task_enter_vehicle(me, st.car, 12000, -1, 1.0, 1);
            } else if host.game_in_front() {
                host.key(true, K_VK_F);
                st.key_vk = K_VK_F;
                st.key_down = true;
                st.key_up_at = now + w.hold_ms as u64;
            }
            et.phase = 4;
        }
        4 => {
            let took = now.wrapping_sub(et.try_at);
            if !in_car && took < 8000 {
                return;
            }
            let w = K_ENTER_WAYS[et.way as usize].clone();
            if in_car {
                et.ok[et.way as usize] += 1;
            }
            host.log(format!(
                "entertest: way '{}' try {}: {} after {} ms",
                w.name,
                et.try_n,
                if in_car { "IN" } else { "NOT in" },
                took
            ));
            if !in_car && !w.key {
                host.clear_ped_tasks(me);
            }
            et.phase = 2;
            et.until = now + if in_car { 2500 } else { 1000 };
        }
        _ => {}
    }
}

pub fn autotest_step<H: Host>(
    host: &mut H,
    st: &mut Autotest,
    et: &mut EnterTest,
    sw: &mut Sweep,
    cfg: &mut AutotestConfig,
    me: u64,
    now: u64,
) {
    if st.done {
        return;
    }
    if st.key_down && now >= st.key_up_at {
        host.key(false, st.key_vk);
        st.key_down = false;
    }
    if cfg.autotest_enter {
        enter_test_step(host, et, st, me, now);
        return;
    }
    if cfg.autotest_sweep {
        if sw.since == 0 {
            sw.since = now;
        }
        let sweep_node = cfg.sweep_node;
        if now.wrapping_sub(sw.since) > 20000 {
            sweep_step(host, sw, st, sweep_node, me, now);
        }
        return;
    }
    let at = host.entity_coords(me);
    if st.part < 0 {
        let ready = (!cfg.mirror || host.mirror_spawned()) && !host.in_any_vehicle(me);
        if !ready {
            st.ready_since = 0;
            return;
        }
        if st.ready_since == 0 {
            st.ready_since = now;
            let front = host.game_in_front() as i32;
            host.log(format!(
                "autotest: ready (mirror {}); starting in 10 s (game window in front: {})",
                cfg.mirror as i32, front
            ));
        }
        if cfg.autotest_teleport {
            let dx = at[0] - cfg.autotest_at[0];
            let dy = at[1] - cfg.autotest_at[1];
            let there = dx * dx + dy * dy < 3.0 * 3.0;
            if !there
                && now.wrapping_sub(st.tp_last_try) >= K_TELEPORT_WAIT_MS
                && st.tp_tries < K_TELEPORT_TRIES_MAX
            {
                st.tp_last_try = now;
                let to = [cfg.autotest_at[0], cfg.autotest_at[1], cfg.autotest_at[2]];
                if st.tp_tries % 2 == 0 {
                    host.set_entity_coords_no_offset(me, to);
                    host.set_entity_heading(me, cfg.autotest_at[3]);
                } else {
                    host.start_player_teleport(to, cfg.autotest_at[3]);
                }
                host.log(format!(
                    "autotest: moving to {:.1} {:.1} {:.1} (try {}, {}), we are {:.0} m away",
                    to[0],
                    to[1],
                    to[2],
                    st.tp_tries + 1,
                    if st.tp_tries % 2 == 0 {
                        "SET_ENTITY_COORDS_NO_OFFSET"
                    } else {
                        "START_PLAYER_TELEPORT"
                    },
                    (dx * dx + dy * dy).sqrt()
                ));
                st.tp_tries += 1;
                st.ready_since = now;
                return;
            }
            if there && now.wrapping_sub(st.tp_last_try) < K_TELEPORT_SETTLE_MS {
                return;
            }
        }
        if now.wrapping_sub(st.ready_since) < K_READY_WAIT_MS {
            return;
        }
        st.start = at;
        let h = if cfg.vista { 0.0 } else { host.entity_heading(me) };
        st.fwd = [-h.sin(), h.cos()];
        st.right = [h.cos(), h.sin()];
        st.origin = st.start;
        st.part = 0;
        st.part_start = now;
        host.reset_total_stats();
        st.base = host.total_stats();
        st.last = st.start;
        host.log(format!(
            "autotest: start at {:.1} {:.1} {:.1}, move={}, jump_mode={}",
            at[0], at[1], at[2], "lead", cfg.jump_mode
        ));
        return;
    }
    if st.settle_until != 0 {
        if now < st.settle_until {
            return;
        }
        st.settle_until = 0;
        host.clear_ped_tasks(me);
        st.part_start = now;
        st.base = host.total_stats();
        st.last[0] = at[0];
        st.last[1] = at[1];
        return;
    }
    let parts = at_parts(cfg);
    let pt = parts[st.part as usize];
    let mx = at[0] - st.last[0];
    let my = at[1] - st.last[1];
    st.moved += (mx * mx + my * my).sqrt();
    st.last[0] = at[0];
    st.last[1] = at[1];
    if (host.local_flags() & F_JUMP) != 0 {
        if now.wrapping_sub(st.last_local_jump_seen) > 900 {
            st.local_jumps += 1;
        }
        st.last_local_jump_seen = now;
    }
    let elapsed = now.wrapping_sub(st.part_start);
    let in_car = host.in_any_vehicle(me);
    if pt.route >= 5 {
        if pt.route == 5 && !st.car_ordered {
            let mode = cfg.car_try.clone();
            if mode == "pool" {
                host.log("autotest: car: resolving our ped to its entity (+0xC51680)".to_string());
                let e = host.resolve_entity(me);
                host.log(format!("autotest: car: our ped entity {:016X}", e));
                if e != 0 {
                    let mk = host.entity_model_of(me);
                    host.scan_for_key(e, mk, "our ped");
                }
                host.log("autotest: car: reading the ped pool".to_string());
                let peds = host.pool_models(3, 4096);
                host.log(format!(
                    "autotest: car: ped pool: {} used, {} read, {} models",
                    peds.used,
                    peds.valid,
                    peds.models.len()
                ));
                for p in peds.models.iter().take(6) {
                    host.log(format!(
                        "autotest: car:   ped model 0x{:016X} name joaat 0x{:08X} x{}",
                        p.key, p.name_hash, p.count
                    ));
                }
                host.log("autotest: car: reading the vehicle pool".to_string());
                let vehs = host.pool_models(2, 8192);
                host.log(format!(
                    "autotest: car: vehicle pool: {} used, {} read, {} models",
                    vehs.used,
                    vehs.valid,
                    vehs.models.len()
                ));
                for v in vehs.models.iter() {
                    host.log(format!(
                        "autotest: car:   vehicle model 0x{:016X} name joaat 0x{:08X} x{}",
                        v.key, v.name_hash, v.count
                    ));
                    host.append_car_file(format!(
                        "0x{:016X} joaat 0x{:08X} x{} (pool)",
                        v.key, v.name_hash, v.count
                    ));
                }
                st.car = 0;
                for v in vehs.models.iter() {
                    host.log(format!(
                        "autotest: car: calling IS_MODEL_A_VEHICLE 0x{:016X}",
                        v.key
                    ));
                    let is_veh = host.model_is_vehicle(v.key);
                    host.log(format!(
                        "autotest: car: it returned {}; calling spawnVehicle",
                        is_veh as i32
                    ));
                    if !is_veh {
                        continue;
                    }
                    let pos = [
                        at[0] + st.fwd[0] * 6.0,
                        at[1] + st.fwd[1] * 6.0,
                        at[2] + 0.5,
                    ];
                    let (ok, made) = host.spawn_vehicle(v.key, pos, 0.0);
                    host.log(format!(
                        "autotest: car: spawnVehicle 0x{:016X}: {}",
                        v.key, ok as i32
                    ));
                    if ok && made != 0 {
                        host.set_entity_as_mission_entity(made);
                        st.car = made;
                        break;
                    }
                }
            } else if mode == "model" {
                let pos = [
                    at[0] + st.fwd[0] * 6.0,
                    at[1] + st.fwd[1] * 6.0,
                    at[2] + 0.5,
                ];
                let (ok, made) = host.spawn_vehicle(K_CAR_MODELS[0], pos, 0.0);
                host.log(format!(
                    "autotest: car: spawnVehicle 0x{:016X}: {}",
                    K_CAR_MODELS[0], ok as i32
                ));
                st.car = if ok { made } else { 0 };
                if st.car != 0 {
                    host.set_entity_as_mission_entity(st.car);
                }
            } else if mode == "ray" {
                st.ray_dir = 0;
                st.ray_handle = 0;
                st.car = 0;
            } else if mode == "lastb" {
                host.log("autotest: car: calling VI_GET_PLAYERS_LAST_VEHICLE_B".to_string());
                st.car = host.last_vehicle(true);
            } else {
                host.log("autotest: car: calling GET_PLAYERS_LAST_VEHICLE".to_string());
                st.car = host.last_vehicle(false);
            }
            host.log(format!(
                "autotest: car: got {}",
                if st.car != 0 { "a vehicle" } else { "nothing" }
            ));
            if st.car != 0 && !host.entity_exists(st.car) {
                st.car = 0;
            }
            if st.car != 0 {
                let c = host.entity_coords(st.car);
                let away = ((c[0] - at[0]).powi(2) + (c[1] - at[1]).powi(2)).sqrt();
                let model = host.entity_model_of(st.car);
                host.log(format!(
                    "autotest: car 0x{:016X} at {:.1} {:.1} {:.1} ({:.0} m away), getting in",
                    model, c[0], c[1], c[2], away
                ));
                if away > 15.0 {
                    host.start_player_teleport([c[0] + 3.0, c[1], c[2] + 0.5], 0.0);
                    host.log("autotest: car: teleporting beside it".to_string());
                }
                host.log("autotest: car: unlocking and TASK_ENTER_VEHICLE".to_string());
                host.set_vehicle_doors_locked(st.car, 1);
                host.task_enter_vehicle(me, st.car, 12000, -1, 2.0, 1);
            } else {
                host.log("autotest: no car within 60 m".to_string());
            }
            st.car_ordered = true;
        }
        if pt.route == 5 && cfg.car_try == "ray" && st.car == 0 && st.ray_dir < 8 {
            if st.ray_handle == 0 {
                let a = st.ray_dir as f32 * 0.785398f32;
                let from = [at[0], at[1], at[2] + 0.5];
                let to = [
                    at[0] + a.cos() * 60.0,
                    at[1] + a.sin() * 60.0,
                    at[2] + 0.5,
                ];
                host.log(format!(
                    "autotest: car: calling START_SHAPE_TEST_CAPSULE, direction {}",
                    st.ray_dir
                ));
                st.ray_handle =
                    host.start_shape_test_capsule(from, to, 3.0, cfg.car_ray_flags, me);
                host.log(format!(
                    "autotest: car: shape test handle {}",
                    st.ray_handle
                ));
                if st.ray_handle == 0 {
                    st.ray_dir = 8;
                }
            } else {
                if st.ray_dir == 0 && !st.ray_logged {
                    host.log("autotest: car: calling GET_SHAPE_TEST_RESULT".to_string());
                }
                st.ray_logged = true;
                let r = host.shape_test_result(st.ray_handle);
                host.log(format!(
                    "autotest: car: direction {}: status {}, hit {}, entity 0x{:X}, at {:.1} {:.1} {:.1}",
                    st.ray_dir,
                    r.status,
                    r.hit as i32,
                    r.entity,
                    r.end[0],
                    r.end[1],
                    r.end[2]
                ));
                if r.status != 1 {
                    if r.hit && r.entity != 0 {
                        let v = r.entity;
                        if host.entity_exists(v) && host.is_entity_a_vehicle(v) {
                            st.car = v;
                            st.car_ordered = false;
                            cfg.car_try = "found".to_string();
                        }
                    }
                    st.ray_dir += 1;
                    st.ray_handle = 0;
                }
            }
        }
        if pt.route == 5
            && st.car != 0
            && !in_car
            && elapsed > u64::from(pt.ms) - 1500
            && !st.put_in
        {
            host.set_ped_into_vehicle(me, st.car, -1);
            host.log("autotest: put in the car (the enter task did not finish)".to_string());
            st.put_in = true;
        }
        if pt.route == 6 && !st.car_ordered && in_car && st.car != 0 {
            let to = [
                at[0] + st.fwd[0] * 150.0,
                at[1] + st.fwd[1] * 150.0,
                at[2],
            ];
            host.task_vehicle_drive_to_coord(me, st.car, to, 14.0, 786603);
            host.log(format!(
                "autotest: driving to {:.1} {:.1}",
                to[0], to[1]
            ));
            st.car_ordered = true;
        }
        if pt.route == 7 && !st.car_ordered && in_car {
            host.task_leave_any_vehicle(me);
            st.car_ordered = true;
        }
    }
    if pt.keys == 6 && elapsed % 4000 < 1500 {
        if now >= st.last_order + 250 {
            host.task_stand_still(me, 300);
            st.last_order = now;
        }
        return;
    }
    if pt.gait != 0 && now >= st.last_order + 250 {
        let mut to = at_point(pt.route, st.wp, st);
        if pt.route == 4 {
            if let Some(ped) = host.mirror_ped() {
                let c = host.entity_coords(ped);
                let ex = c[0] - at[0];
                let ey = c[1] - at[1];
                let el = (ex * ex + ey * ey).sqrt();
                if el > 0.1 {
                    to = [c[0] + ex / el * 4.0, c[1] + ey / el * 4.0, c[2]];
                }
                if el < 1.0 && now.wrapping_sub(st.last_near) > 1000 {
                    st.last_near = now;
                    host.log(format!("autotest: bump: {:.2} m from the copy", el));
                }
            }
        }
        let dx = to[0] - at[0];
        let dy = to[1] - at[1];
        if pt.route != 4 && dx * dx + dy * dy < 1.5 * 1.5 {
            st.wp += 1;
            to = at_point(pt.route, st.wp, st);
        }
        host.task_go_to_coord_any_means(me, to, pt.gait as f32);
        st.last_order = now;
    }
    if st.jump_key_at != 0 && now >= st.jump_key_at {
        st.jump_key_at = 0;
        let on = host.active_tasks(me);
        let front = host.game_in_front() as i32;
        host.log(format!(
            "autotest: standing jump: front {}, tasks on:{}; pressing B",
            front, on
        ));
        host.key(true, K_VK_B);
        st.key_vk = K_VK_B;
        st.key_down = true;
        st.key_up_at = now + 120;
    }
    if pt.jumps != 0
        && st.jumps_done < pt.jumps
        && elapsed
            > (st.jumps_done as u64 + 1) * u64::from(pt.ms) / (pt.jumps as u64 + 1)
    {
        st.jumps_done += 1;
        if pt.gait == 0 && host.game_in_front() {
            host.clear_ped_tasks(me);
            st.jump_key_at = now + 1000;
        } else if host.game_in_front() {
            host.clear_ped_tasks(me);
            if pt.gait != 0 {
                st.last_order = now + 700;
            }
            host.key(true, K_VK_B);
            st.key_vk = K_VK_B;
            st.key_down = true;
            st.key_up_at = now + 120;
        } else {
            host.task_jump(me);
        }
    }
    if pt.keys != 0 && pt.keys <= 2 && st.held == 0 && host.game_in_front() {
        host.key(true, K_VK_W);
        if pt.keys == 2 {
            host.key(true, K_VK_SPACE);
        }
        st.held = pt.keys;
    }
    if pt.keys == 5 && elapsed > (st.tp_done as u64 + 1) * 6000 {
        st.tp_done += 1;
        let hd = host.entity_heading(me);
        let h = hd / K_RAD_TO_DEG;
        let to = [
            at[0] - h.sin() * 20.0,
            at[1] + h.cos() * 20.0,
            at[2] + 0.5,
        ];
        host.start_player_teleport(to, hd);
        host.log(format!("autotest: teleport {}, 20 m ahead", st.tp_done));
        st.last_order = now + 1500;
    }
    if pt.keys == 3 && host.game_in_front() {
        const K_DIR: [[i32; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];
        if st.held == 0 && elapsed > 400 {
            host.key(true, K_VK_TAB);
            st.held = 3;
            st.wheel_turn += 1;
        }
        if st.held == 3 && elapsed < 2400 && now >= st.last_order + 50 {
            let d = K_DIR[(st.wheel_turn % 4) as usize];
            host.mouse(d[0] * 40, d[1] * 40);
            st.last_order = now;
        }
        if st.held == 3 && elapsed >= 2400 {
            host.key(false, K_VK_TAB);
            st.held = -1;
        }
    }
    if pt.keys == 4 && host.game_in_front() {
        if st.held == 0 && elapsed < 600 {
            if now >= st.last_order + 30 {
                host.mouse(0, 60);
                st.last_order = now;
            }
        } else if st.held == 0 {
            host.key(true, K_VK_Z);
            st.held = 4;
            st.last_order = now;
        }
        if st.held == 4
            && elapsed > 1000
            && elapsed < u64::from(pt.ms) - 500
            && now >= st.last_order + 500
        {
            host.key(true, K_VK_X);
            st.key_down = true;
            st.key_vk = K_VK_X;
            st.key_up_at = now + 120;
            st.last_order = now;
        }
    }
    if elapsed < u64::from(pt.ms) {
        return;
    }
    if st.held == 1 || st.held == 2 {
        host.key(false, K_VK_W);
        if st.held == 2 {
            host.key(false, K_VK_SPACE);
        }
    }
    if st.held == 3 {
        host.key(false, K_VK_TAB);
    }
    if st.held == 4 {
        host.key(false, K_VK_Z);
    }
    st.held = 0;
    at_part_report(host, st, &pt, now);
    if pt.gait != 0 {
        host.task_stand_still(me, 1500);
        st.settle_until = now + K_SETTLE_MS;
    } else {
        host.clear_ped_tasks(me);
    }
    st.part += 1;
    if st.part >= parts.len() as i32 {
        let m = host.total_stats();
        let js = host.jump_summary();
        host.log(format!(
            "autotest: done | whole run: mirror off avg {:.2} m, max {:.2} m, along the motion {:+.2} m, placed {} | jumps:{}",
            if m.n != 0 { m.err_sum / m.n as f64 } else { 0.0 },
            m.err_max,
            if m.lag_n != 0 { m.lag_sum / m.lag_n as f64 } else { 0.0 },
            m.placed,
            js
        ));
        st.done = true;
        return;
    }
    st.part_start = now;
    st.base = host.total_stats();
    st.wp = 0;
    st.car_ordered = false;
    st.tp_done = 0;
    st.jumps_done = 0;
    st.local_jumps = 0;
    st.moved = 0.0;
    if !cfg.vista {
        st.start[0] = at[0];
        st.start[1] = at[1];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity_mem::{PoolModel, PoolScan};
    use std::collections::VecDeque;

    fn approx(a: [f32; 3], b: [f32; 3]) -> bool {
        (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3 && (a[2] - b[2]).abs() < 1e-3
    }

    struct Mock {
        logs: Vec<String>,
        front: bool,
        keys: Vec<(bool, u16)>,
        mice: Vec<(i32, i32)>,
        me_pos: [f32; 3],
        me_heading: f32,
        car_id: u64,
        car_pos: [f32; 3],
        in_car: bool,
        mirror_spawn: bool,
        mirror_ped: Option<u64>,
        mirror_pos: [f32; 3],
        issued: i32,
        skipped: i32,
        jump_summary: String,
        stats: MirrorStats,
        flags: u8,
        active_tasks: String,
        teleports: Vec<([f32; 3], f32)>,
        coords_set: Vec<[f32; 3]>,
        headings_set: Vec<f32>,
        cleared: Vec<u64>,
        stood: Vec<(u64, i32)>,
        go_to: Vec<(u64, [f32; 3], f32)>,
        jump_tasks: Vec<u64>,
        resets: u32,
        get_vehicle: u64,
        exists_ok: bool,
        is_vehicle: bool,
        vehicle_model: u64,
        entity_model: u64,
        last_vehicle_result: u64,
        last_vehicle_b: Option<bool>,
        spawn_ok: bool,
        spawn_made: u64,
        spawn_calls: Vec<(u64, [f32; 3], f32)>,
        mission: Vec<u64>,
        doors: Vec<(u64, i32)>,
        enter_tasks: Vec<(u64, u64, i32, i32, f32, i32)>,
        leave_tasks: Vec<u64>,
        into_vehicle: Vec<(u64, u64, i32)>,
        drive_calls: Vec<(u64, u64, [f32; 3], f32, i32)>,
        resolve: u64,
        scans: Vec<(u64, u64, String)>,
        peds_pool: PoolScan,
        vehs_pool: PoolScan,
        model_veh: Vec<(u64, bool)>,
        car_file: Vec<String>,
        node_result: (bool, [f32; 3], f32),
        node_calls: Vec<[f32; 3]>,
        capsule_calls: Vec<([f32; 3], [f32; 3], f32, i32)>,
        shape_start: i32,
        shape_results: VecDeque<ShapeHit>,
        phone: bool,
        phone_sets: Vec<bool>,
        kill_ms: Vec<i32>,
        car_requests: Vec<u64>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                logs: Vec::new(),
                front: true,
                keys: Vec::new(),
                mice: Vec::new(),
                me_pos: [0.0, 0.0, 0.0],
                me_heading: 0.0,
                car_id: 0x7777,
                car_pos: [0.0, 50.0, 0.0],
                in_car: false,
                mirror_spawn: false,
                mirror_ped: None,
                mirror_pos: [0.0, 0.0, 0.0],
                issued: 0,
                skipped: 0,
                jump_summary: String::new(),
                stats: MirrorStats::default(),
                flags: 0,
                active_tasks: String::new(),
                teleports: Vec::new(),
                coords_set: Vec::new(),
                headings_set: Vec::new(),
                cleared: Vec::new(),
                stood: Vec::new(),
                go_to: Vec::new(),
                jump_tasks: Vec::new(),
                resets: 0,
                get_vehicle: 0,
                exists_ok: true,
                is_vehicle: false,
                vehicle_model: 0,
                entity_model: 0,
                last_vehicle_result: 0,
                last_vehicle_b: None,
                spawn_ok: false,
                spawn_made: 0,
                spawn_calls: Vec::new(),
                mission: Vec::new(),
                doors: Vec::new(),
                enter_tasks: Vec::new(),
                leave_tasks: Vec::new(),
                into_vehicle: Vec::new(),
                drive_calls: Vec::new(),
                resolve: 0,
                scans: Vec::new(),
                peds_pool: PoolScan::default(),
                vehs_pool: PoolScan::default(),
                model_veh: Vec::new(),
                car_file: Vec::new(),
                node_result: (false, [0.0; 3], 0.0),
                node_calls: Vec::new(),
                capsule_calls: Vec::new(),
                shape_start: 0,
                shape_results: VecDeque::new(),
                phone: true,
                phone_sets: Vec::new(),
                kill_ms: Vec::new(),
                car_requests: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn game_in_front(&mut self) -> bool {
            self.front
        }
        fn key(&mut self, down: bool, vk: u16) {
            self.keys.push((down, vk));
        }
        fn mouse(&mut self, dx: i32, dy: i32) {
            self.mice.push((dx, dy));
        }
        fn entity_coords(&mut self, ent: u64) -> [f32; 3] {
            if ent == self.car_id {
                self.car_pos
            } else if Some(ent) == self.mirror_ped {
                self.mirror_pos
            } else {
                self.me_pos
            }
        }
        fn entity_heading(&mut self, _ent: u64) -> f32 {
            self.me_heading
        }
        fn in_any_vehicle(&mut self, _me: u64) -> bool {
            self.in_car
        }
        fn mirror_spawned(&mut self) -> bool {
            self.mirror_spawn
        }
        fn mirror_ped(&mut self) -> Option<u64> {
            if self.mirror_spawn {
                self.mirror_ped
            } else {
                None
            }
        }
        fn mirror_issued(&mut self) -> i32 {
            self.issued
        }
        fn mirror_skipped(&mut self) -> i32 {
            self.skipped
        }
        fn jump_summary(&mut self) -> String {
            self.jump_summary.clone()
        }
        fn total_stats(&mut self) -> MirrorStats {
            self.stats.clone()
        }
        fn reset_total_stats(&mut self) {
            self.resets += 1;
            self.stats = MirrorStats::default();
        }
        fn local_flags(&mut self) -> u8 {
            self.flags
        }
        fn clear_ped_tasks(&mut self, me: u64) {
            self.cleared.push(me);
        }
        fn task_stand_still(&mut self, me: u64, ms: i32) {
            self.stood.push((me, ms));
        }
        fn task_go_to_coord_any_means(&mut self, me: u64, to: [f32; 3], gait: f32) {
            self.go_to.push((me, to, gait));
        }
        fn task_jump(&mut self, me: u64) {
            self.jump_tasks.push(me);
        }
        fn active_tasks(&mut self, _me: u64) -> String {
            self.active_tasks.clone()
        }
        fn set_entity_coords_no_offset(&mut self, _me: u64, to: [f32; 3]) {
            self.coords_set.push(to);
        }
        fn set_entity_heading(&mut self, _me: u64, heading: f32) {
            self.headings_set.push(heading);
        }
        fn start_player_teleport(&mut self, to: [f32; 3], heading: f32) {
            self.teleports.push((to, heading));
        }
        fn get_vehicle_ped_is_using(&mut self, _me: u64) -> u64 {
            self.get_vehicle
        }
        fn entity_exists(&mut self, ent: u64) -> bool {
            ent == self.car_id && self.exists_ok
        }
        fn is_entity_a_vehicle(&mut self, _ent: u64) -> bool {
            self.is_vehicle
        }
        fn vehicle_model(&mut self, _veh: u64) -> u64 {
            self.vehicle_model
        }
        fn entity_model_of(&mut self, _ent: u64) -> u64 {
            self.entity_model
        }
        fn last_vehicle(&mut self, b: bool) -> u64 {
            self.last_vehicle_b = Some(b);
            self.last_vehicle_result
        }
        fn spawn_vehicle(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64) {
            self.spawn_calls.push((model, pos, heading));
            (self.spawn_ok, self.spawn_made)
        }
        fn set_entity_as_mission_entity(&mut self, ent: u64) {
            self.mission.push(ent);
        }
        fn set_vehicle_doors_locked(&mut self, veh: u64, lock: i32) {
            self.doors.push((veh, lock));
        }
        fn task_enter_vehicle(
            &mut self,
            me: u64,
            veh: u64,
            timeout: i32,
            seat: i32,
            speed: f32,
            flag: i32,
        ) {
            self.enter_tasks.push((me, veh, timeout, seat, speed, flag));
        }
        fn task_leave_any_vehicle(&mut self, me: u64) {
            self.leave_tasks.push(me);
        }
        fn set_ped_into_vehicle(&mut self, me: u64, veh: u64, seat: i32) {
            self.into_vehicle.push((me, veh, seat));
        }
        fn task_vehicle_drive_to_coord(
            &mut self,
            me: u64,
            veh: u64,
            to: [f32; 3],
            speed: f32,
            flags: i32,
        ) {
            self.drive_calls.push((me, veh, to, speed, flags));
        }
        fn resolve_entity(&mut self, _ent: u64) -> u64 {
            self.resolve
        }
        fn scan_for_key(&mut self, e: u64, key: u64, what: &str) {
            self.scans.push((e, key, what.to_string()));
        }
        fn pool_models(&mut self, ty: i32, _max_slots: i32) -> PoolScan {
            if ty == 3 {
                self.peds_pool.clone()
            } else {
                self.vehs_pool.clone()
            }
        }
        fn model_is_vehicle(&mut self, model: u64) -> bool {
            self.model_veh
                .iter()
                .find(|(m, _)| *m == model)
                .map(|(_, v)| *v)
                .unwrap_or(false)
        }
        fn append_car_file(&mut self, line: String) {
            self.car_file.push(line);
        }
        fn vehicle_node_with_heading(&mut self, want: [f32; 3]) -> (bool, [f32; 3], f32) {
            self.node_calls.push(want);
            self.node_result
        }
        fn start_shape_test_capsule(
            &mut self,
            from: [f32; 3],
            to: [f32; 3],
            radius: f32,
            flags: i32,
            _me: u64,
        ) -> i32 {
            self.capsule_calls.push((from, to, radius, flags));
            self.shape_start
        }
        fn shape_test_result(&mut self, _handle: i32) -> ShapeHit {
            self.shape_results.pop_front().unwrap_or_default()
        }
        fn phone_off(&mut self) -> bool {
            self.phone
        }
        fn set_phone_off(&mut self, off: bool) {
            self.phone = off;
            self.phone_sets.push(off);
        }
        fn set_kill_ms(&mut self, ms: i32) {
            self.kill_ms.push(ms);
        }
        fn request_car(&mut self, model: u64) {
            self.car_requests.push(model);
        }
    }

    #[test]
    fn tables_select_by_config_and_points_follow_route_shapes() {
        let mut cfg = AutotestConfig::default();
        assert_eq!(at_parts(&cfg).len(), 9);
        assert_eq!(at_parts(&cfg)[0].name, "still");
        cfg.vista = true;
        assert_eq!(at_parts(&cfg).len(), 10);
        assert_eq!(at_parts(&cfg)[2].route, 8);
        cfg.vista = false;
        cfg.autotest_tp = true;
        assert_eq!(at_parts(&cfg)[1].name, "walk and jump 20 m");
        assert_eq!(at_parts(&cfg)[1].keys, 5);
        cfg.autotest_tp = false;
        cfg.autotest_weapon = true;
        assert_eq!(at_parts(&cfg)[6].keys, 4);
        cfg.autotest_weapon = false;
        cfg.autotest_car = true;
        assert_eq!(at_parts(&cfg)[3].route, 7);
        cfg.autotest_car = false;
        cfg.autotest_bump = true;
        assert_eq!(at_parts(&cfg)[6].name, "bump and jump");
        let mut st = Autotest::new();
        st.start = [10.0, 20.0, 30.0];
        st.fwd = [0.0, 1.0];
        st.right = [1.0, 0.0];
        assert_eq!(at_point(0, 5, &st), [10.0, 20.0, 30.0]);
        assert!(approx(at_point(1, 2, &st), [18.0, 20.0, 30.0]));
        assert!(approx(at_point(2, 1, &st), [14.0, 32.0, 30.0]));
        assert!(approx(at_point(2, 7, &st), [14.0, 50.0, 30.0]));
        assert!(approx(at_point(10, 1, &st), [10.0, 20.0, 30.0]));
        assert!(approx(at_point(10, 0, &st), [10.0, 38.0, 30.0]));
        assert!(approx(at_point(11, 1, &st), [12.0, 30.0, 30.0]));
        let circle = at_point(8, 3, &st);
        assert!((circle[0] - 17.0).abs() < 1e-2);
        assert!((circle[1] - 28.0).abs() < 1e-2);
    }

    #[test]
    fn start_waits_for_mirror_teleports_with_alternating_methods_and_starts() {
        let mut h = Mock::new();
        let mut cfg = AutotestConfig::default();
        cfg.mirror = true;
        let mut st = Autotest::new();
        let mut et = EnterTest::new();
        let mut sw = Sweep::new();
        h.me_pos = [-2300.0, -5900.0, 3.0];
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1000);
        assert!(h.logs.is_empty());
        assert_eq!(st.ready_since, 0);

        h.mirror_spawn = true;
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 2000);
        assert_eq!(st.ready_since, 2000);
        assert_eq!(h.coords_set.len(), 1);
        assert!(approx(h.coords_set[0], [-2283.9, -5936.5, 2.9]));
        assert_eq!(h.headings_set, vec![0.0]);
        assert_eq!(
            h.logs[0],
            "autotest: ready (mirror 1); starting in 10 s (game window in front: 1)"
        );
        assert!(h.logs[1].starts_with("autotest: moving to -2283.9 -5936.5 2.9 (try 1, SET_ENTITY_COORDS_NO_OFFSET), we are "));
        assert!(h.logs[1].ends_with(" m away"));
        assert_eq!(st.tp_tries, 1);
        assert_eq!(st.ready_since, 2000);
        assert_eq!(st.part, -1);

        h.me_pos = [-2283.9, -5936.5, 2.9];
        h.me_heading = 1.5707963;
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 3000);
        assert_eq!(st.tp_tries, 1);
        assert!(h.teleports.is_empty());
        assert_eq!(st.part, -1);

        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 6000);
        assert_eq!(st.part, -1);

        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 12000);
        assert_eq!(st.part, 0);
        assert_eq!(st.part_start, 12000);
        assert_eq!(h.resets, 1);
        assert_eq!(st.last, [-2283.9, -5936.5, 2.9]);
        assert!((st.fwd[0] + 1.0).abs() < 1e-4);
        assert!(st.fwd[1].abs() < 1e-3);
        assert!(st.right[0].abs() < 1e-3);
        assert!((st.right[1] - 1.0).abs() < 1e-4);
        assert_eq!(
            h.logs.last().unwrap(),
            "autotest: start at -2283.9 -5936.5 2.9, move=lead, jump_mode=23"
        );

        let mut h2 = Mock::new();
        let mut st2 = Autotest::new();
        h2.me_pos = [-2300.0, -5900.0, 3.0];
        autotest_step(&mut h2, &mut st2, &mut et, &mut sw, &mut cfg, 50, 1000);
        h2.mirror_spawn = true;
        autotest_step(&mut h2, &mut st2, &mut et, &mut sw, &mut cfg, 50, 2000);
        autotest_step(&mut h2, &mut st2, &mut et, &mut sw, &mut cfg, 50, 3000);
        assert_eq!(h2.teleports.len(), 1);
        assert!(h2.logs.last().unwrap().contains("(try 2, START_PLAYER_TELEPORT)"));
        assert_eq!(st2.tp_tries, 2);
    }

    #[test]
    fn walk_orders_advance_waypoints_count_jumps_and_bump_on_mirror() {
        let mut h = Mock::new();
        let mut cfg = AutotestConfig::default();
        let mut st = Autotest::new();
        st.part = 2;
        st.part_start = 1000;
        st.last = [0.0, 0.0, 0.0];
        let mut et = EnterTest::new();
        let mut sw = Sweep::new();
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1000);
        assert_eq!(h.go_to.len(), 1);
        assert!(approx(h.go_to[0].1, [0.0, 8.0, 0.0]));
        assert_eq!(h.go_to[0].2, 1.0);

        h.flags = F_JUMP;
        h.me_pos = [1.0, 0.0, 0.0];
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1250);
        assert_eq!(st.local_jumps, 1);
        assert!((st.moved - 1.0).abs() < 1e-4);
        assert_eq!(h.go_to.len(), 2);
        h.me_pos = [2.0, 0.0, 0.0];
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1500);
        assert_eq!(st.last_local_jump_seen, 1500);
        assert_eq!(st.local_jumps, 1);

        h.flags = 0;
        h.me_pos = [0.5, 7.5, 0.0];
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 2000);
        assert_eq!(st.wp, 1);
        assert_eq!(h.go_to.len(), 4);
        assert!(approx(h.go_to[3].1, [8.0, 8.0, 0.0]));

        let mut cfg_b = AutotestConfig::default();
        cfg_b.autotest_bump = true;
        let mut stb = Autotest::new();
        stb.part = 2;
        stb.part_start = 0;
        stb.last = [0.0, 0.0, 0.0];
        h.mirror_spawn = true;
        h.mirror_ped = Some(99);
        h.mirror_pos = [4.0, 0.0, 0.0];
        h.me_pos = [0.0, 0.0, 0.0];
        let mut hb = Mock::new();
        hb.mirror_spawn = true;
        hb.mirror_ped = Some(99);
        hb.mirror_pos = [4.0, 0.0, 0.0];
        autotest_step(&mut hb, &mut stb, &mut et, &mut sw, &mut cfg_b, 50, 5000);
        let last_go = hb.go_to.last().unwrap();
        assert!(approx(last_go.1, [8.0, 0.0, 0.0]));
        assert_eq!(last_go.2, 2.0);
        hb.mirror_pos = [3.5, 0.0, 0.0];
        hb.me_pos = [3.0, 0.0, 0.0];
        stb.last_order = 0;
        autotest_step(&mut hb, &mut stb, &mut et, &mut sw, &mut cfg_b, 50, 6000);
        assert_eq!(
            hb.logs.last().unwrap(),
            "autotest: bump: 0.50 m from the copy"
        );
        assert_eq!(stb.last_near, 6000);
    }

    #[test]
    fn keyboard_part_presses_w_standing_jump_sequence_releases_and_falls_back_to_task_jump() {
        let mut h = Mock::new();
        let mut cfg = AutotestConfig::default();
        let mut st = Autotest::new();
        st.part = 4;
        st.part_start = 1000;
        st.last = [0.0, 0.0, 0.0];
        let mut et = EnterTest::new();
        let mut sw = Sweep::new();
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1001);
        assert_eq!(h.keys, vec![(true, K_VK_W)]);
        assert_eq!(st.held, 1);
        assert_eq!(st.jumps_done, 0);

        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1001 + 2501);
        assert_eq!(st.jumps_done, 1);
        assert_eq!(h.cleared, vec![50]);
        assert_eq!(st.jump_key_at, 1001 + 2501 + 1000);
        assert!(h.jump_tasks.is_empty());

        h.active_tasks = " 5 7".to_string();
        let at = st.jump_key_at;
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, at);
        assert_eq!(
            h.logs.last().unwrap(),
            "autotest: standing jump: front 1, tasks on: 5 7; pressing B"
        );
        assert_eq!(h.keys.last().unwrap(), &(true, K_VK_B));
        assert!(st.key_down);
        assert_eq!(st.key_vk, K_VK_B);
        assert_eq!(st.key_up_at, at + 120);

        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, at + 120);
        assert_eq!(h.keys.last().unwrap(), &(false, K_VK_B));
        assert!(!st.key_down);

        let mut h2 = Mock::new();
        let mut st2 = Autotest::new();
        st2.part = 1;
        st2.jumps_done = 0;
        st2.part_start = 0;
        st2.last = [0.0, 0.0, 0.0];
        h2.front = false;
        autotest_step(&mut h2, &mut st2, &mut et, &mut sw, &mut cfg, 50, 2801);
        assert_eq!(st2.jumps_done, 1);
        assert_eq!(h2.jump_tasks, vec![50]);
        assert!(h2.cleared.is_empty());
        assert!(h2.keys.is_empty());
        assert_eq!(st2.jump_key_at, 0);
    }

    #[test]
    fn keyboard_sprint_part_holds_w_and_space_and_releases_both_at_end() {
        let mut h = Mock::new();
        let mut cfg = AutotestConfig::default();
        let mut st = Autotest::new();
        st.part = 6;
        st.jumps_done = 2;
        st.part_start = 1000;
        st.last = [0.0, 0.0, 0.0];
        let mut et = EnterTest::new();
        let mut sw = Sweep::new();
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1001);
        assert_eq!(h.keys, vec![(true, K_VK_W), (true, K_VK_SPACE)]);
        assert_eq!(st.held, 2);
        assert!(h.go_to.is_empty());
        h.me_pos = [0.0, 0.0, 0.0];
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1001 + 8000);
        assert_eq!(h.keys[h.keys.len() - 2..], [(false, K_VK_W), (false, K_VK_SPACE)]);
        assert_eq!(st.held, 0);
        assert_eq!(st.part, 7);
        assert_eq!(h.cleared, vec![50]);
        assert!(h.logs[0].starts_with("autotest: part 'teclado: sprint y saltar'"));
    }

    #[test]
    fn weapon_wheel_and_aim_shoot_key_sequences() {
        let mut h = Mock::new();
        let mut cfg = AutotestConfig::default();
        cfg.autotest_weapon = true;
        let mut st = Autotest::new();
        st.part = 1;
        st.part_start = 1000;
        st.last = [0.0, 0.0, 0.0];
        let mut et = EnterTest::new();
        let mut sw = Sweep::new();
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1401);
        assert_eq!(h.keys, vec![(true, K_VK_TAB)]);
        assert_eq!(st.held, 3);
        assert_eq!(st.wheel_turn, 1);
        assert_eq!(h.mice, vec![(0, 40)]);
        assert_eq!(st.last_order, 1401);
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1450);
        assert_eq!(h.mice, vec![(0, 40)]);
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1451);
        assert_eq!(h.mice, vec![(0, 40), (0, 40)]);
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 3400);
        assert_eq!(h.keys.last().unwrap(), &(false, K_VK_TAB));
        assert_eq!(st.held, -1);
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 5000);
        assert_eq!(st.part, 2);

        st.part_start = 10000;
        st.held = 0;
        st.last_order = 0;
        h.keys.clear();
        h.mice.clear();
        h.logs.clear();
        h.me_pos = [0.0, 0.0, 0.0];
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 10030);
        assert_eq!(h.mice, vec![(0, 60)]);
        assert!(h.keys.is_empty());
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 10600);
        assert_eq!(h.keys, vec![(true, K_VK_Z)]);
        assert_eq!(st.held, 4);
        assert_eq!(st.last_order, 10600);
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 11100);
        assert_eq!(h.keys.last().unwrap(), &(true, K_VK_X));
        assert!(st.key_down);
        assert_eq!(st.key_vk, K_VK_X);
        assert_eq!(st.key_up_at, 11220);
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 11220);
        assert_eq!(h.keys.last().unwrap(), &(false, K_VK_X));
        assert!(!st.key_down);
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 18000);
        assert_eq!(h.keys.last().unwrap(), &(false, K_VK_Z));
        assert_eq!(st.held, 0);
        assert_eq!(st.part, 3);
        assert!(h.logs.iter().any(|l| l.starts_with("autotest: part 'aim and shoot'")));
    }

    #[test]
    fn part_report_format_and_done_line_use_base_deltas() {
        let mut h = Mock::new();
        let mut st = Autotest::new();
        st.base = MirrorStats::default();
        st.part_start = 1000;
        st.moved = 12.4;
        st.local_jumps = 2;
        st.issued0 = 3;
        st.skipped0 = 1;
        h.issued = 10;
        h.skipped = 4;
        h.jump_summary = " way1 anim 1 rose 0 of 2".to_string();
        h.stats.n = 20;
        h.stats.err_sum = 4.0;
        h.stats.err_max = 0.75;
        h.stats.lag_n = 10;
        h.stats.lag_sum = 2.5;
        h.stats.want_speed_sum = 100.0;
        h.stats.speed_sum = 80.0;
        h.stats.gait_match = 18;
        h.stats.gait_speed_match = 9;
        h.stats.placed = 5;
        h.stats.veh_frames = 10;
        h.stats.veh_match = 7;
        h.stats.car_n = 4;
        h.stats.car_err_sum = 1.2;
        h.stats.weapon_changes = 2;
        h.stats.aim_frames = 6;
        h.stats.shots_out = 3;
        h.stats.shots_in = 1;
        h.stats.aim_n = 5;
        h.stats.aim_err_sum = 15.0;
        let pt = K_PARTS[1];
        at_part_report(&mut h, &mut st, &pt, 15000);
        assert_eq!(
            h.logs[0],
            "autotest: part 'standing jumps' (lead, 14 s): we moved 12 m, jumped 2 of 4 | mirror off avg 0.20 m (max 0.75 in the run so far), along the motion +0.25 m, speed 80% of ours (10.0 m/s), gait matches 90% (by speed 45%), placed 5 | gaits by speed (asked: still/walk/run/sprint) - | orders 7 given 3 held | car: our frames in it 10, mirror in the same seat 70%, car copy off avg 0.30 m | weapon: changes 2, aimed 6 frames, shots ours 3 mirror 1, aim facing off 3 deg (5 frames) | jumps: way1 anim 1 rose 0 of 2"
        );
        assert_eq!(st.issued0, 10);
        assert_eq!(st.skipped0, 4);

        let mut h2 = Mock::new();
        let mut st2 = Autotest::new();
        st2.part = 8;
        st2.part_start = 0;
        st2.base = MirrorStats::default();
        h2.stats.n = 2;
        h2.stats.err_sum = 1.0;
        h2.stats.err_max = 0.5;
        h2.stats.lag_n = 2;
        h2.stats.lag_sum = 0.4;
        h2.stats.placed = 3;
        let mut et = EnterTest::new();
        let mut sw = Sweep::new();
        let mut cfg = AutotestConfig::default();
        autotest_step(&mut h2, &mut st2, &mut et, &mut sw, &mut cfg, 50, 6000);
        assert!(h2.logs[0].starts_with("autotest: part 'final stand'"));
        assert_eq!(
            h2.logs[1],
            "autotest: done | whole run: mirror off avg 0.50 m, max 0.50 m, along the motion +0.20 m, placed 3 | jumps:"
        );
        assert!(st2.done);
        assert_eq!(st2.part, 9);
        assert_eq!(h2.cleared, vec![50]);
    }

    #[test]
    fn gait_part_end_stands_then_settles_and_resets_base() {
        let mut h = Mock::new();
        let mut cfg = AutotestConfig::default();
        let mut st = Autotest::new();
        st.part = 2;
        st.part_start = 0;
        st.base = MirrorStats::default();
        st.last = [0.0, 0.0, 0.0];
        let mut et = EnterTest::new();
        let mut sw = Sweep::new();
        h.me_pos = [0.125, 0.25, 0.0];
        h.stats.n = 1;
        h.stats.placed = 2;
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 22000);
        assert_eq!(h.stood, vec![(50, 1500)]);
        assert_eq!(st.settle_until, 23600);
        assert_eq!(st.part, 3);
        assert_eq!(st.base.placed, 2);
        assert_eq!(st.wp, 0);
        assert_eq!(st.moved, 0.0);
        assert_eq!(st.start, [0.125, 0.25, 0.0]);

        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 23000);
        assert!(h.cleared.is_empty());
        h.stats.placed = 4;
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 23600);
        assert_eq!(st.settle_until, 0);
        assert_eq!(h.cleared, vec![50]);
        assert_eq!(st.part_start, 23600);
        assert_eq!(st.base.placed, 4);
        assert_eq!(st.last[0], 0.125);
        assert_eq!(st.last[1], 0.25);
    }

    #[test]
    fn car_model_spawn_teleports_enters_put_in_then_drive_and_leave_routes() {
        let mut h = Mock::new();
        let mut cfg = AutotestConfig::default();
        cfg.autotest_car = true;
        cfg.car_try = "model".to_string();
        let mut st = Autotest::new();
        st.part = 1;
        st.part_start = 1000;
        st.last = [0.0, 0.0, 0.0];
        let mut et = EnterTest::new();
        let mut sw = Sweep::new();
        h.spawn_ok = true;
        h.spawn_made = 0x7777;
        h.entity_model = 0xABC;
        h.car_pos = [0.0, 50.0, 0.0];
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1001);
        assert_eq!(h.spawn_calls.len(), 1);
        assert_eq!(h.spawn_calls[0].0, K_CAR_MODELS[0]);
        assert!(approx(h.spawn_calls[0].1, [0.0, 6.0, 0.5]));
        assert_eq!(h.mission, vec![0x7777]);
        assert_eq!(st.car, 0x7777);
        assert!(st.car_ordered);
        assert_eq!(h.teleports.len(), 1);
        assert!(approx(h.teleports[0].0, [3.0, 50.0, 0.5]));
        assert_eq!(h.doors, vec![(0x7777, 1)]);
        assert_eq!(h.enter_tasks, vec![(50, 0x7777, 12000, -1, 2.0, 1)]);
        assert_eq!(
            h.logs,
            vec![
                "autotest: car: spawnVehicle 0xAB8A9425D879B1C4: 1",
                "autotest: car: got a vehicle",
                "autotest: car 0x0000000000000ABC at 0.0 50.0 0.0 (50 m away), getting in",
                "autotest: car: teleporting beside it",
                "autotest: car: unlocking and TASK_ENTER_VEHICLE",
            ]
        );
        h.logs.clear();
        st.last = [0.0, 0.0, 0.0];
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1001 + 13501);
        assert_eq!(h.into_vehicle, vec![(50, 0x7777, -1)]);
        assert_eq!(
            h.logs,
            vec!["autotest: put in the car (the enter task did not finish)"]
        );
        h.logs.clear();
        st.last = [0.0, 0.0, 0.0];
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1001 + 15000);
        assert!(h.logs[0].starts_with("autotest: part 'enter the car'"));
        assert_eq!(st.part, 2);
        assert!(!st.car_ordered);

        h.logs.clear();
        h.in_car = true;
        st.last = [0.0, 0.0, 0.0];
        st.part_start = 50000;
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 50000);
        assert_eq!(h.drive_calls.len(), 1);
        assert_eq!(h.drive_calls[0].1, 0x7777);
        assert!(approx(h.drive_calls[0].2, [0.0, 150.0, 0.0]));
        assert_eq!(h.drive_calls[0].3, 14.0);
        assert_eq!(h.drive_calls[0].4, 786603);
        assert_eq!(h.logs.last().unwrap(), "autotest: driving to 0.0 150.0");
        assert!(st.car_ordered);

        let mut h3 = Mock::new();
        let mut st3 = Autotest::new();
        let mut cfg3 = AutotestConfig::default();
        cfg3.autotest_car = true;
        st3.part = 3;
        h3.in_car = true;
        h3.me_pos = [5.0, 5.0, 0.0];
        st3.last = [5.0, 5.0, 0.0];
        autotest_step(&mut h3, &mut st3, &mut et, &mut sw, &mut cfg3, 50, 1);
        assert_eq!(h3.leave_tasks, vec![50]);
        assert!(st3.car_ordered);
    }

    #[test]
    fn car_last_mode_reports_nothing_without_vehicle() {
        let mut h = Mock::new();
        let mut cfg = AutotestConfig::default();
        cfg.autotest_car = true;
        let mut st = Autotest::new();
        st.part = 1;
        let mut et = EnterTest::new();
        let mut sw = Sweep::new();
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 100);
        assert_eq!(h.last_vehicle_b, Some(false));
        assert_eq!(
            h.logs,
            vec![
                "autotest: car: calling GET_PLAYERS_LAST_VEHICLE",
                "autotest: car: got nothing",
                "autotest: no car within 60 m"
            ]
        );
        assert!(st.car_ordered);
        assert_eq!(st.car, 0);

        let mut h2 = Mock::new();
        let mut st2 = Autotest::new();
        st2.part = 1;
        h2.last_vehicle_result = 0x7777;
        h2.car_pos = [2.0, 2.0, 0.0];
        h2.entity_model = 0x55;
        let mut cfg2 = AutotestConfig::default();
        cfg2.autotest_car = true;
        cfg2.car_try = "lastb".to_string();
        autotest_step(&mut h2, &mut st2, &mut et, &mut sw, &mut cfg2, 50, 100);
        assert_eq!(h2.last_vehicle_b, Some(true));
        assert_eq!(st2.car, 0x7777);
        assert!(h2.teleports.is_empty());
        assert!(h2.logs[0].starts_with("autotest: car: calling VI_GET_PLAYERS_LAST_VEHICLE_B"));
        assert_eq!(h2.enter_tasks.len(), 1);
    }

    #[test]
    fn car_ray_mode_starts_capsule_waits_and_adopts_vehicle_entity() {
        let mut h = Mock::new();
        let mut cfg = AutotestConfig::default();
        cfg.autotest_car = true;
        cfg.car_try = "ray".to_string();
        cfg.car_ray_flags = 2;
        let mut st = Autotest::new();
        st.part = 1;
        st.part_start = 0;
        st.last = [0.0, 0.0, 0.0];
        let mut et = EnterTest::new();
        let mut sw = Sweep::new();
        h.shape_start = 5;
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 100);
        assert_eq!(st.ray_handle, 5);
        assert_eq!(st.ray_dir, 0);
        assert_eq!(h.capsule_calls.len(), 1);
        assert!(approx(h.capsule_calls[0].0, [0.0, 0.0, 0.5]));
        assert!(approx(h.capsule_calls[0].1, [60.0, 0.0, 0.5]));
        assert_eq!(h.capsule_calls[0].2, 3.0);
        assert_eq!(h.capsule_calls[0].3, 2);
        assert_eq!(
            h.logs,
            vec![
                "autotest: car: got nothing",
                "autotest: no car within 60 m",
                "autotest: car: calling START_SHAPE_TEST_CAPSULE, direction 0",
                "autotest: car: shape test handle 5",
            ]
        );
        h.logs.clear();
        h.shape_results.push_back(ShapeHit {
            status: 1,
            hit: false,
            end: [0.0; 3],
            entity: 0,
        });
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 101);
        assert_eq!(st.ray_handle, 5);
        assert_eq!(st.ray_dir, 0);
        assert!(st.ray_logged);
        assert_eq!(h.logs[0], "autotest: car: calling GET_SHAPE_TEST_RESULT");
        assert_eq!(
            h.logs[1],
            "autotest: car: direction 0: status 1, hit 0, entity 0x0, at 0.0 0.0 0.0"
        );
        h.logs.clear();
        h.shape_results.push_back(ShapeHit {
            status: 2,
            hit: true,
            end: [10.0, 5.0, 0.5],
            entity: 0x8888,
        });
        h.car_id = 0x8888;
        h.is_vehicle = true;
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 102);
        assert_eq!(
            h.logs[0],
            "autotest: car: direction 0: status 2, hit 1, entity 0x8888, at 10.0 5.0 0.5"
        );
        assert_eq!(st.ray_dir, 1);
        assert_eq!(st.ray_handle, 0);
        assert_eq!(st.car, 0x8888);
        assert!(!st.car_ordered);
        assert_eq!(cfg.car_try, "found");
    }

    #[test]
    fn car_pool_mode_logs_pools_scans_ped_and_spawns_vehicle() {
        let mut h = Mock::new();
        let mut cfg = AutotestConfig::default();
        cfg.autotest_car = true;
        cfg.car_try = "pool".to_string();
        let mut st = Autotest::new();
        st.part = 1;
        st.last = [0.0, 0.0, 0.0];
        let mut et = EnterTest::new();
        let mut sw = Sweep::new();
        h.resolve = 0x5550;
        h.entity_model = 0x111;
        h.peds_pool = PoolScan {
            models: vec![
                PoolModel { key: 0xA1, name_hash: 0xB1, count: 1 },
                PoolModel { key: 0xA2, name_hash: 0xB2, count: 2 },
            ],
            used: 9,
            valid: 2,
        };
        h.vehs_pool = PoolScan {
            models: vec![
                PoolModel { key: 0xC1, name_hash: 0xD1, count: 1 },
                PoolModel { key: 0xC2, name_hash: 0xD2, count: 3 },
            ],
            used: 10,
            valid: 2,
        };
        h.model_veh = vec![(0xC1, false), (0xC2, true)];
        h.spawn_ok = true;
        h.spawn_made = 0x9999;
        h.car_id = 0x9999;
        h.car_pos = [0.0, 6.0, 0.5];
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 100);
        assert_eq!(h.scans, vec![(0x5550, 0x111, "our ped".to_string())]);
        assert_eq!(
            h.car_file,
            vec![
                "0x00000000000000C1 joaat 0x000000D1 x1 (pool)",
                "0x00000000000000C2 joaat 0x000000D2 x3 (pool)"
            ]
        );
        assert_eq!(h.spawn_calls.len(), 1);
        assert_eq!(h.spawn_calls[0].0, 0xC2);
        assert!(approx(h.spawn_calls[0].1, [0.0, 6.0, 0.5]));
        assert_eq!(h.mission, vec![0x9999]);
        assert_eq!(st.car, 0x9999);
        let expected: Vec<&str> = vec![
            "autotest: car: resolving our ped to its entity (+0xC51680)",
            "autotest: car: our ped entity 0000000000005550",
            "autotest: car: reading the ped pool",
            "autotest: car: ped pool: 9 used, 2 read, 2 models",
            "autotest: car:   ped model 0x00000000000000A1 name joaat 0x000000B1 x1",
            "autotest: car:   ped model 0x00000000000000A2 name joaat 0x000000B2 x2",
            "autotest: car: reading the vehicle pool",
            "autotest: car: vehicle pool: 10 used, 2 read, 2 models",
            "autotest: car:   vehicle model 0x00000000000000C1 name joaat 0x000000D1 x1",
            "autotest: car:   vehicle model 0x00000000000000C2 name joaat 0x000000D2 x3",
            "autotest: car: calling IS_MODEL_A_VEHICLE 0x00000000000000C1",
            "autotest: car: it returned 0; calling spawnVehicle",
            "autotest: car: calling IS_MODEL_A_VEHICLE 0x00000000000000C2",
            "autotest: car: it returned 1; calling spawnVehicle",
            "autotest: car: spawnVehicle 0x00000000000000C2: 1",
        ];
        assert_eq!(&h.logs[..expected.len()], &expected[..]);
    }

    #[test]
    fn enter_test_runs_phases_task_keys_and_finishes_with_report() {
        let mut h = Mock::new();
        let mut st = Autotest::new();
        let mut et = EnterTest::new();
        let mut sw = Sweep::new();
        let mut cfg = AutotestConfig::default();
        cfg.autotest_enter = true;
        h.phone = true;
        h.get_vehicle = 0x7777;
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 1000);
        assert_eq!(et.since, 1000);
        assert!(et.phone_was);
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 26000);
        assert_eq!(et.phase, 1);
        assert_eq!(h.car_requests, vec![K_CAR_MODELS[0]]);
        assert_eq!(
            h.logs,
            vec!["entertest: starting (game window in front: 1): making a car"]
        );
        h.logs.clear();
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 27000);
        assert_eq!(et.phase, 1);
        assert!(h.logs.is_empty());
        h.in_car = true;
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 27001);
        assert_eq!(st.car, 0x7777);
        assert_eq!(et.phase, 2);
        assert_eq!(h.logs, vec!["entertest: in the car; getting out in 3 s"]);
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 30001);
        assert_eq!(h.leave_tasks, vec![50]);
        assert_eq!(et.until, 34001);
        h.in_car = false;
        h.logs.clear();
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 34001);
        assert_eq!(et.phase, 3);
        assert_eq!(et.until, 38001);
        h.car_pos = [3.0, 4.0, 0.0];
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 38001);
        assert_eq!(et.phase, 4);
        assert_eq!(et.try_n, 1);
        assert_eq!(et.n[0], 1);
        assert_eq!(h.enter_tasks, vec![(50, 0x7777, 12000, -1, 1.0, 1)]);
        assert_eq!(h.phone_sets, vec![true]);
        assert_eq!(h.kill_ms, vec![1000]);
        assert_eq!(
            h.logs,
            vec!["entertest: way 'task, story script every 1000 ms' try 1: 5.0 m from the car, window in front 1"]
        );
        h.logs.clear();
        h.in_car = true;
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 38002);
        assert_eq!(et.ok[0], 1);
        assert_eq!(et.phase, 2);
        assert_eq!(et.until, 40502);
        assert_eq!(
            h.logs,
            vec!["entertest: way 'task, story script every 1000 ms' try 1: IN after 1 ms"]
        );

        let mut h2 = Mock::new();
        let mut st2 = Autotest::new();
        let mut et2 = EnterTest::new();
        et2.phase = 3;
        et2.until = 0;
        et2.since = 500;
        et2.way = 7;
        et2.ok[0] = 2;
        et2.n[0] = 3;
        et2.phone_was = true;
        h2.phone = false;
        enter_test_step(&mut h2, &mut et2, &mut st2, 50, 1000);
        assert_eq!(h2.phone_sets, vec![true]);
        assert_eq!(
            h2.logs[0],
            "entertest: done | task, story script every 1000 ms: 2/3 | F 120 ms, phone blocked, story script every 1000 ms: 0/0 | F 120 ms, phone free, story script every 1000 ms: 0/0 | F 120 ms, phone blocked, story script every frame: 0/0 | task, story script every frame: 0/0 | F 120 ms, phone free, story script every frame: 0/0 | F held 1500 ms, phone blocked, story script every frame: 0/0"
        );
        assert_eq!(
            h2.logs[1],
            "autotest: done | whole run: mirror off avg 0.00 m, max 0.00 m, along the motion +0.00 m, placed 0 | jumps:"
        );
        assert!(st2.done);

        let mut h3 = Mock::new();
        let mut st3 = Autotest::new();
        let mut et3 = EnterTest::new();
        et3.phase = 3;
        et3.until = 0;
        et3.since = 1;
        et3.way = 0;
        st3.car = 0;
        enter_test_step(&mut h3, &mut et3, &mut st3, 50, 2000);
        assert_eq!(h3.logs, vec!["entertest: the car is gone; stopped"]);
        assert!(st3.done);
    }

    #[test]
    fn enter_test_not_in_clears_only_task_ways_and_f_key_ways_wait_for_hold() {
        let mut h = Mock::new();
        let mut st = Autotest::new();
        let mut et = EnterTest::new();
        let mut sw = Sweep::new();
        let mut cfg = AutotestConfig::default();
        cfg.autotest_enter = true;
        st.car = 0x7777;
        h.car_pos = [0.0, 0.0, 0.0];
        et.phase = 4;
        et.until = 0;
        et.since = 1;
        et.way = 1;
        et.try_n = 1;
        et.try_at = 1000;
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 5000);
        assert!(h.logs.is_empty());
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 9000);
        assert_eq!(
            h.logs,
            vec!["entertest: way 'F 120 ms, phone blocked, story script every 1000 ms' try 1: NOT in after 8000 ms"]
        );
        assert!(h.cleared.is_empty());
        assert_eq!(et.phase, 2);
        assert_eq!(et.until, 10000);

        et.phase = 4;
        et.way = 0;
        et.try_at = 20000;
        et.until = 0;
        h.logs.clear();
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 29000);
        assert_eq!(h.cleared, vec![50]);
        assert!(h.logs[0].ends_with("NOT in after 9000 ms"));
    }

    #[test]
    fn sweep_step_uses_node_capsule_then_adopts_vehicle_and_ends() {
        let mut h = Mock::new();
        let mut st = Autotest::new();
        let mut sw = Sweep::new();
        let me = 50u64;
        h.node_result = (true, [-2255.0, -5520.0, 11.0], 0.5);
        h.shape_start = 9;
        sweep_step(&mut h, &mut sw, &mut st, true, me, 1000);
        assert_eq!(sw.point, 0);
        assert_eq!(sw.phase, 1);
        assert_eq!(h.node_calls.len(), 1);
        assert!(approx(h.node_calls[0], [-2250.0, -5523.0, 10.0]));
        assert_eq!(
            h.logs,
            vec![
                "autotest: sweep: starting (24 points around Jason's house)",
                "autotest: sweep: calling GET_CLOSEST_VEHICLE_NODE_WITH_HEADING",
                "autotest: sweep: it returned 1, node -2255.0 -5520.0 11.0",
                "autotest: sweep: point 0 at -2255.0 -5520.0 12.0",
            ]
        );
        assert_eq!(h.teleports.len(), 1);
        assert!(approx(h.teleports[0].0, [-2255.0, -5520.0, 12.0]));
        assert_eq!(h.teleports[0].1, 0.0);
        assert_eq!(sw.until, 7000);

        h.logs.clear();
        sweep_step(&mut h, &mut sw, &mut st, true, me, 7000);
        assert_eq!(sw.handle, 9);
        assert_eq!(h.capsule_calls.len(), 1);
        assert!(approx(h.capsule_calls[0].0, [0.0, 0.0, 0.2]));
        assert!(approx(h.capsule_calls[0].1, [80.0, 0.0, 0.2]));
        assert_eq!(h.capsule_calls[0].2, 1.0);
        assert_eq!(h.capsule_calls[0].3, 2);

        h.shape_results.push_back(ShapeHit {
            status: 1,
            hit: false,
            end: [0.0; 3],
            entity: 0,
        });
        sweep_step(&mut h, &mut sw, &mut st, true, me, 7001);
        assert_eq!(sw.handle, 9);
        h.shape_results.push_back(ShapeHit {
            status: 2,
            hit: true,
            end: [10.0, 5.0, 0.0],
            entity: 0,
        });
        sweep_step(&mut h, &mut sw, &mut st, true, me, 7002);
        assert_eq!(sw.handle, 0);
        assert_eq!(sw.phase, 2);
        assert_eq!(sw.enter_tries, 0);
        assert_eq!(sw.until, 9502);
        let d = (10.0f32 * 10.0 + 25.0).sqrt();
        assert_eq!(
            h.logs[0],
            format!("autotest: sweep: point 0 direction 0: a vehicle at 10.0 5.0 0.0 ({:.0} m)", d)
        );
        let t = &h.teleports[1];
        assert!((t.0[0] - (10.0 - 10.0 / d * 2.0)).abs() < 1e-3);
        assert!((t.0[1] - (5.0 - 5.0 / d * 2.0)).abs() < 1e-3);
        assert_eq!(t.0[2], 0.5);
        assert!((t.1 - (-10.0f32).atan2(5.0f32)).abs() < 1e-4);

        h.logs.clear();
        h.front = true;
        h.in_car = false;
        sweep_step(&mut h, &mut sw, &mut st, true, me, 9502);
        assert_eq!(h.keys.last().unwrap(), &(true, K_VK_F));
        assert!(st.key_down);
        assert_eq!(st.key_vk, K_VK_F);
        assert_eq!(st.key_up_at, 9702);
        assert_eq!(h.logs, vec!["autotest: sweep: pressing F (try 1)"]);
        assert_eq!(sw.until, 13502);
        sweep_step(&mut h, &mut sw, &mut st, true, me, 13502);
        assert_eq!(sw.enter_tries, 2);
        sweep_step(&mut h, &mut sw, &mut st, true, me, 17502);
        assert_eq!(sw.enter_tries, 3);
        sweep_step(&mut h, &mut sw, &mut st, true, me, 21502);
        assert_eq!(sw.enter_tries, 4);
        assert_eq!(
            h.logs.last().unwrap(),
            "autotest: sweep: did not get in; next directions"
        );
        assert_eq!(sw.phase, 1);
        assert_eq!(sw.dir, 1);

        sw.phase = 2;
        sw.dir = 0;
        sw.until = 0;
        sw.enter_tries = 0;
        h.logs.clear();
        h.in_car = true;
        h.get_vehicle = 0x7777;
        h.vehicle_model = 0xABC;
        h.me_pos = [-2255.0, -5520.0, 12.0];
        sweep_step(&mut h, &mut sw, &mut st, true, me, 30000);
        assert_eq!(
            h.logs[0],
            "autotest: sweep: in a vehicle, model 0x0000000000000ABC, at -2255.0 -5520.0 12.0"
        );
        assert_eq!(h.car_file, vec!["0x0000000000000ABC -2255.0 -5520.0 12.0"]);
        assert_eq!(h.leave_tasks, vec![50]);
        assert_eq!(sw.phase, 3);
        assert_eq!(sw.until, 34000);
        h.logs.clear();
        sweep_step(&mut h, &mut sw, &mut st, true, me, 34000);
        assert_eq!(
            h.logs,
            vec![
                "autotest: sweep: found a car model",
                "autotest: done | whole run: mirror off avg 0.00 m, max 0.00 m, along the motion +0.00 m, placed 0 | jumps:",
            ]
        );
        assert!(st.done);

        let mut h2 = Mock::new();
        let mut st2 = Autotest::new();
        let mut sw2 = Sweep::new();
        sw2.point = 24;
        sw2.phase = 0;
        sweep_step(&mut h2, &mut sw2, &mut st2, false, me, 0);
        assert_eq!(h2.logs[0], "autotest: sweep: no car found at 24 points");
        assert!(st2.done);
    }

    #[test]
    fn dispatch_sets_sweep_delay_and_skips_when_done() {
        let mut h = Mock::new();
        let mut st = Autotest::new();
        let mut et = EnterTest::new();
        let mut sw = Sweep::new();
        let mut cfg = AutotestConfig::default();
        cfg.autotest_sweep = true;
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 500);
        assert_eq!(sw.since, 500);
        assert!(h.logs.is_empty());
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 20500);
        assert_eq!(sw.since, 500);
        assert!(h.logs.is_empty());
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 20501);
        assert_eq!(
            h.logs[0],
            "autotest: sweep: starting (24 points around Jason's house)"
        );
        st.done = true;
        h.logs.clear();
        autotest_step(&mut h, &mut st, &mut et, &mut sw, &mut cfg, 50, 99999);
        assert!(h.logs.is_empty());
    }
}
