use crate::anim;
use crate::blend;
use crate::combatsync::K_APPLY_FORCE;
use crate::interp;
use crate::jitter;
use crate::push_stage::EntityLabel;
use crate::remote_timing;
use crate::vehicle_owner;
use crate::wire;

pub const K_BIKE_NATIVE: u64 = 0xDEDA33888CCE42E0;

#[derive(Clone, Debug)]
pub struct DriveConfig {
    pub timing: remote_timing::TimingConfig,
    pub params: jitter::Params,
    pub error_blend_ms: i32,
    pub car_snap: f32,
    pub car_pull: f32,
    pub car_snap_lift: f32,
    pub car_snap_lift_moving: f32,
    pub car_lift: f32,
    pub observe: bool,
    pub enter_keep: bool,
    pub enter_anim: bool,
}

impl Default for DriveConfig {
    fn default() -> Self {
        DriveConfig {
            timing: remote_timing::TimingConfig::default(),
            params: jitter::Params::default(),
            error_blend_ms: 200,
            car_snap: 15.0,
            car_pull: 2.0,
            car_snap_lift: 0.3,
            car_snap_lift_moving: 0.05,
            car_lift: 2.0,
            observe: false,
            enter_keep: true,
            enter_anim: true,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CarStats {
    pub n: i32,
    pub snaps: i32,
    pub wheels: i32,
    pub still: i32,
    pub rot_set: i32,
    pub carried: i32,
    pub err_sum: f64,
    pub err_max: f64,
    pub agl_sum: f64,
    pub agl_max: f64,
    pub pose_agl_sum: f64,
    pub speed_sum: f64,
    pub spin_n: i32,
    pub yaw_sent: f64,
    pub yaw_shown: f64,
    pub ahead_sum: f64,
    pub behind_sum: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CarMirrorStats {
    pub car_n: i32,
    pub car_err_sum: f64,
    pub car_err_max: f64,
    pub car_rise_max: f64,
    pub car_driver_n: i32,
    pub car_driver_in: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeatRemote {
    pub kind: u8,
    pub veh_net: u16,
    pub seat: i8,
    pub spawned: bool,
    pub ped: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JackHold {
    pub net: u16,
    pub seat: i8,
    pub victim: u16,
    pub until: u64,
}

#[derive(Clone, Debug)]
pub struct DriveRemote {
    pub ped: u64,
    pub kind: u8,
    pub spawned: bool,
    pub spawned_model: u64,
    pub next_spawn_try: u64,
    pub name: String,
    pub state: EntityLabel,
    pub veh_net: u16,
    pub seat: i8,
    pub timing: remote_timing::TimingRemote,
    pub blend: blend::Offset,
    pub car: CarStats,
    pub car_blends_seen: u32,
    pub car_since: u64,
    pub car_prev_t: u64,
    pub car_prev_z: f32,
    pub car_ride_h: f32,
    pub car_prev_yaw: f32,
    pub car_contact: u64,
    pub car_yaw_rate: f32,
    pub car_have_yaw: bool,
    pub car_can_turn: bool,
    pub car_air_since: u64,
    pub car_boat: i32,
    pub car_air_n: i32,
    pub car_placed: bool,
    pub car_carried: bool,
    pub car_spot: [f32; 2],
    pub car_spot_at: u64,
    pub car_still: bool,
    pub last_err: f32,
    pub controls_at: u64,
    pub controls: anim::Controls,
    pub kept_in: bool,
    pub leaving: u64,
    pub hidden_no_car: bool,
    pub last_seat_try: u64,
    pub have_motion: bool,
    pub motion: anim::MotionNode,
    pub motion_at: u64,
    pub aiming: bool,
    pub weapon: bool,
    pub aim_at: [f32; 3],
    pub aim_at_when: u64,
}

impl Default for DriveRemote {
    fn default() -> Self {
        DriveRemote {
            ped: 0,
            kind: wire::ENTITY_PLAYER,
            spawned: false,
            spawned_model: 0,
            next_spawn_try: 0,
            name: String::new(),
            state: EntityLabel::default(),
            veh_net: 0,
            seat: 0,
            timing: remote_timing::TimingRemote::default(),
            blend: blend::Offset::default(),
            car: CarStats::default(),
            car_blends_seen: 0,
            car_since: 0,
            car_prev_t: 0,
            car_prev_z: 0.0,
            car_ride_h: 0.0,
            car_prev_yaw: 0.0,
            car_contact: 0,
            car_yaw_rate: 0.0,
            car_have_yaw: false,
            car_can_turn: false,
            car_air_since: 0,
            car_boat: -1,
            car_air_n: 0,
            car_placed: false,
            car_carried: false,
            car_spot: [0.0; 2],
            car_spot_at: 0,
            car_still: false,
            last_err: 0.0,
            controls_at: 0,
            controls: anim::Controls::default(),
            kept_in: false,
            leaving: 0,
            hidden_no_car: false,
            last_seat_try: 0,
            have_motion: false,
            motion: anim::MotionNode::default(),
            motion_at: 0,
            aiming: false,
            weapon: false,
            aim_at: [0.0; 3],
            aim_at_when: 0,
        }
    }
}

#[derive(Debug)]
pub struct DriveFlow {
    pub apply_force: i8,
    pub speed_vec_state: i8,
    pub ped_vel_faulted: bool,
    pub ground_state: i8,
    pub mstats: CarMirrorStats,
    pub mtotal: CarMirrorStats,
}

impl Default for DriveFlow {
    fn default() -> Self {
        DriveFlow {
            apply_force: -1,
            speed_vec_state: 0,
            ped_vel_faulted: false,
            ground_state: 0,
            mstats: CarMirrorStats::default(),
            mtotal: CarMirrorStats::default(),
        }
    }
}

pub trait Host: remote_timing::Host {
    fn does_entity_exist(&mut self, entity: u64) -> bool;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn entity_height_above_ground(&mut self, entity: u64) -> f32;
    fn entity_heading(&mut self, entity: u64) -> f32;
    fn entity_rotation(&mut self, entity: u64) -> [f32; 3];
    fn set_entity_coords_no_offset(&mut self, entity: u64, pos: [f32; 3]);
    fn set_entity_heading(&mut self, entity: u64, heading: f32);
    fn set_entity_rotation(&mut self, entity: u64, rot: [f32; 3]);
    fn set_entity_velocity(&mut self, entity: u64, vel: [f32; 3]);
    fn set_entity_visible(&mut self, entity: u64, visible: bool);
    fn set_entity_collision(&mut self, entity: u64, collide: bool);
    fn is_vehicle_on_all_wheels(&mut self, vehicle: u64) -> bool;
    fn is_model_a_boat(&mut self, model: u64) -> bool;
    fn model_of(&mut self, entity: u64) -> u64;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn model_flag(&mut self, hash: u64, model: u64) -> Option<bool>;
    fn speed_vec_native(&mut self, entity: u64) -> Result<[f32; 3], ()>;
    fn ground_z_native(&mut self, pos: [f32; 3]) -> Result<Option<f32>, ()>;
    fn apply_turn_force(&mut self, car: u64, amount: f32) -> bool;
    fn remotes(&mut self) -> Vec<SeatRemote>;
    fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64;
    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool;
    fn vehicle_for(&mut self, net: u16) -> u64;
    fn my_id(&mut self) -> i32;
    fn veh_info(&mut self, net: u16) -> Option<vehicle_owner::VehInfo>;
    fn jack_hold(&mut self) -> JackHold;
    fn task_leave_any_vehicle(&mut self, ped: u64);
    fn set_ped_into_vehicle(&mut self, ped: u64, vehicle: u64, seat: i32);
    fn driveby_remote(&mut self, id: u16, ped: u64, aiming: bool, at: [f32; 3], now: u64);
    fn set_current_ped_weapon(&mut self, ped: u64, weapon: u64) -> bool;
    fn now_ms(&mut self) -> u64;
    fn log(&mut self, line: String);
}

pub const K_SET_CURRENT_PED_WEAPON: u64 = 0xAB6883F352096D4D;

pub fn guarded_set_weapon<H: Host>(host: &mut H, ped: u64, weapon: u64) -> bool {
    host.set_current_ped_weapon(ped, weapon)
}

pub fn can_assist_turn<H: Host>(host: &mut H, model: u64) -> bool {
    if model == 0 || !host.native_exists(K_BIKE_NATIVE) {
        return false;
    }
    match host.model_flag(K_BIKE_NATIVE, model) {
        Some(v) => !v,
        None => false,
    }
}

pub fn guarded_speed_vec<H: Host>(
    flow: &mut DriveFlow,
    host: &mut H,
    vehicle: u64,
) -> Option<[f32; 3]> {
    if flow.speed_vec_state < 0 {
        return None;
    }
    match host.speed_vec_native(vehicle) {
        Ok(out) => {
            if flow.speed_vec_state == 0 {
                flow.speed_vec_state = 1;
                host.log("vehicle: GET_ENTITY_SPEED_VECTOR ok (using physics velocity)".to_string());
            }
            Some(out)
        }
        Err(()) => {
            if flow.speed_vec_state == 0 {
                flow.speed_vec_state = -1;
                host.log("vehicle: GET_ENTITY_SPEED_VECTOR faulted: falling back".to_string());
            }
            None
        }
    }
}

pub fn guarded_ped_velocity<H: Host>(
    flow: &mut DriveFlow,
    host: &mut H,
    ped: u64,
) -> Option<[f32; 3]> {
    if flow.ped_vel_faulted {
        return None;
    }
    match host.speed_vec_native(ped) {
        Ok(out) => Some(out),
        Err(()) => {
            flow.ped_vel_faulted = true;
            host.log("jump: GET_ENTITY_SPEED_VECTOR faulted on a ped".to_string());
            None
        }
    }
}

pub fn guarded_ground_z<H: Host>(
    flow: &mut DriveFlow,
    host: &mut H,
    x: f32,
    y: f32,
    z: f32,
) -> Option<f32> {
    if flow.ground_state < 0 {
        return None;
    }
    match host.ground_z_native([x, y, z]) {
        Ok(gz) => {
            if flow.ground_state == 0 {
                flow.ground_state = 1;
                host.log("vehicle: GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD ok".to_string());
            }
            gz
        }
        Err(()) => {
            if flow.ground_state == 0 {
                flow.ground_state = -1;
                host.log(
                    "vehicle: GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD faulted: falling back".to_string(),
                );
            }
            None
        }
    }
}

pub fn apply_turn_impulse<H: Host>(
    flow: &mut DriveFlow,
    host: &mut H,
    car: u64,
    amount: f32,
) -> bool {
    if flow.apply_force < 0 {
        flow.apply_force = if host.native_exists(K_APPLY_FORCE) { 1 } else { 0 };
    }
    if flow.apply_force == 0 {
        return false;
    }
    if amount == 0.0 {
        return true;
    }
    if !host.apply_turn_force(car, amount) {
        flow.apply_force = 0;
        host.log("car: APPLY_FORCE_TO_ENTITY faulted (guarded), turning by rotation alone".to_string());
        return false;
    }
    true
}

pub fn remote_driver<H: Host>(host: &mut H, id: u16) -> bool {
    let info = match host.veh_info(id) {
        Some(i) => i,
        None => return false,
    };
    let my = host.my_id();
    if my < 0 || info.owner == 0 || i32::from(info.owner) == my {
        return false;
    }
    match info.seats.get(&-1) {
        Some(&driver) => driver == info.owner,
        None => false,
    }
}

pub fn car_time<H: Host>(host: &mut H, cfg: &DriveConfig, rm: &DriveRemote, now: u64) -> u32 {
    let rt = remote_timing::render_time(host, &cfg.timing, &cfg.params, &rm.timing, now);
    if rm.timing.local_clock || rm.timing.samples.is_empty() {
        return rt;
    }
    let mut t = host.shared_now(now);
    let cap = rm
        .timing
        .samples
        .back()
        .unwrap()
        .0
        .wrapping_add(cfg.timing.car_predict_ms as u32);
    if wire::tdiff(t, cap) > 0 {
        t = cap;
    }
    if wire::tdiff(t, rt) > 0 {
        t
    } else {
        rt
    }
}

fn update_mirror_car(m: &mut CarMirrorStats, err: f32, dz: f32, driver: i32) {
    m.car_n += 1;
    m.car_err_sum += err as f64;
    if err as f64 > m.car_err_max {
        m.car_err_max = err as f64;
    }
    if -dz as f64 > m.car_rise_max {
        m.car_rise_max = -dz as f64;
    }
    if driver >= 0 {
        m.car_driver_n += 1;
        m.car_driver_in += driver;
    }
}

pub fn drive_vehicle<H: Host>(
    host: &mut H,
    flow: &mut DriveFlow,
    cfg: &DriveConfig,
    id: u16,
    rm: &mut DriveRemote,
    now: u64,
    observer: [f32; 3],
) {
    if !host.does_entity_exist(rm.ped) {
        host.log(format!(
            "vehicle {}: the game removed our copy; creating it again",
            id
        ));
        rm.spawned = false;
        rm.ped = 0;
        rm.next_spawn_try = now.wrapping_add(1000);
        return;
    }
    let shown_at = car_time(host, cfg, rm, now);
    let mut p = match remote_timing::pose_at(&cfg.timing, &rm.timing, shown_at) {
        Some(p) => p,
        None => return,
    };
    if cfg.error_blend_ms > 0 && !rm.timing.local_clock {
        let eased = blend::step(
            &mut rm.blend,
            p.pos,
            p.vel,
            now,
            cfg.error_blend_ms as u32,
            cfg.car_snap,
        );
        p.pos = eased;
    }
    let age = wire::tdiff(shown_at, rm.timing.samples.back().unwrap().0);
    rm.car.ahead_sum += age as f64;
    let shared = host.shared_now(now);
    rm.car.behind_sum += wire::tdiff(shared, shown_at) as f64;
    let cur_start = host.entity_coords(rm.ped);
    let mut cur = cur_start;
    let dx = p.pos[0] - cur[0];
    let dy = p.pos[1] - cur[1];
    let mut dz = p.pos[2] - cur[2];
    let mut err = (dx * dx + dy * dy + dz * dz).sqrt();
    let err_h = (dx * dx + dy * dy).sqrt();
    if rm.timing.local_clock || cfg.observe {
        let mut driver = -1i32;
        for pr in host.remotes() {
            if pr.kind == wire::ENTITY_PLAYER && pr.veh_net == id && pr.seat < 0 {
                driver = if pr.spawned && host.ped_in_seat(rm.ped, -1) == pr.ped {
                    1
                } else {
                    0
                };
            }
        }
        update_mirror_car(&mut flow.mstats, err, dz, driver);
        update_mirror_car(&mut flow.mtotal, err, dz, driver);
    }
    let wheels = host.is_vehicle_on_all_wheels(rm.ped);
    let cur_agl = host.entity_height_above_ground(rm.ped);
    if wheels && cur_agl >= 0.20 && cur_agl <= 1.5 {
        rm.car_ride_h = if rm.car_ride_h > 0.0 {
            rm.car_ride_h * 0.9 + cur_agl * 0.1
        } else {
            cur_agl
        };
    }
    if rm.car_boat < 0 {
        let model = host.model_of(rm.ped);
        rm.car_boat = if host.is_model_a_boat(model) { 1 } else { 0 };
        rm.car_can_turn = rm.car_boat == 0 && can_assist_turn(host, rm.spawned_model);
    }
    let is_boat = rm.car_boat == 1;
    let near_ground = cur_agl >= 0.0 && cur_agl < 1.35;
    let grounded =
        !is_boat && (wheels || (near_ground && p.vel[2] > -2.5 && p.vel[2] < 2.5 && dz < 1.0));
    let pose_horiz = p.vel[0].hypot(p.vel[1]);
    let pose_speed = (p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1] + p.vel[2] * p.vel[2]).sqrt();
    let snap = !rm.car_placed || err_h > cfg.car_snap || dz.abs() > 3.0;
    if snap {
        let moving = pose_horiz > 2.0;
        let want_lift = if moving {
            cfg.car_snap_lift_moving
        } else {
            cfg.car_snap_lift.min(0.05)
        };
        let mut place_z = p.pos[2] + want_lift;
        if !is_boat {
            if let Some(gz) = guarded_ground_z(flow, host, p.pos[0], p.pos[1], p.pos[2] + 2.0) {
                if (p.pos[2] - gz).abs() < 2.0 {
                    let ride_min = if rm.car_ride_h > 0.0 {
                        rm.car_ride_h
                    } else {
                        0.22
                    };
                    place_z = place_z.max(gz + ride_min + if moving { 0.02 } else { 0.04 });
                }
            }
        }
        host.set_entity_coords_no_offset(rm.ped, [p.pos[0], p.pos[1], place_z]);
        cur[2] = place_z;
        dz = p.pos[2] - cur[2];
        err = (dx * dx + dy * dy + dz * dz).sqrt();
        if rm.car_placed {
            rm.car.snaps += 1;
        }
        rm.car_placed = true;
        rm.car_still = false;
    }
    let flat = grounded && !snap && p.rot[0].abs() < 0.04 && p.rot[1].abs() < 0.04;
    let rot_scale = 1.0f32;
    let r_rot = host.entity_rotation(rm.ped);
    let resting = !snap && rm.car_still && grounded && wheels && pose_speed < 0.3;
    let ox = cur[0] - observer[0];
    let oy = cur[1] - observer[1];
    let distance2 = ox * ox + oy * oy;
    let frame = if rm.car_prev_t != 0 && now > rm.car_prev_t {
        now - rm.car_prev_t
    } else {
        0
    };
    let moved = (cur[0] - rm.car_spot[0]).hypot(cur[1] - rm.car_spot[1]);
    let driven = rm.car_can_turn
        && !snap
        && !rm.timing.local_clock
        && grounded
        && p.has_spin
        && age >= 0
        && age < cfg.timing.car_predict_ms
        && remote_driver(host, id);
    let nearby = driven && !rm.car_carried && frame != 0 && frame <= 100 && distance2 < 60.0 * 60.0;
    let small_gap = err_h < 1.0 && dz.abs() < 0.4;
    let level = nearby
        && p.vel[2].abs() < 0.8
        && p.rot[0].abs() < 0.12
        && p.rot[1].abs() < 0.13
        && r_rot[0].abs() < 0.16
        && r_rot[1].abs() < 0.16;
    let braking = rm.controls_at != 0
        && now.wrapping_sub(rm.controls_at) <= 2000
        && (rm.controls.brake > 0.05 || rm.controls.handbrake > 0.05);
    let at_ride_height = braking
        && rm.car_contact != 0
        && frame <= 55
        && rm.car_ride_h > 0.0
        && (cur_agl - rm.car_ride_h).abs() < 0.08;
    let settling =
        level && small_gap && (wheels || at_ride_height) && pose_speed < if braking { 5.0 } else { 2.0 };
    let stuck = moved <= 0.02 && now.wrapping_sub(rm.car_spot_at) >= 100;
    let on_road = nearby && wheels && !stuck;
    let mut impulse: Option<f32> = None;
    if on_road && rm.car_have_yaw {
        if rm.car_contact == 0 {
            rm.car_contact = now;
        }
        impulse = interp::turn_impulse(
            r_rot[2],
            rm.car_prev_yaw,
            p.heading,
            p.spin[2],
            frame,
            &mut rm.car_yaw_rate,
        );
    } else {
        rm.car_contact = 0;
        rm.car_yaw_rate = 0.0;
    }
    let turning = level
        && rm.car_contact != 0
        && now.wrapping_sub(rm.car_contact) >= 200
        && age < 125
        && pose_horiz > 0.6
        && interp::in_bend(p.spin[2])
        && err_h < 0.8
        && dz.abs() < 0.12
        && (p.rot[0] - r_rot[0]).abs() < if pose_horiz < 5.0 { 0.07 } else { 0.035 }
        && (p.rot[1] - r_rot[1]).abs() < 0.12;
    let keep_tilt = resting || settling || turning;
    let mut rot_off = true;
    if turning && impulse.is_some() && apply_turn_impulse(flow, host, rm.ped, impulse.unwrap()) {
        rot_off = false;
    } else if keep_tilt || flat {
        let delta = host.entity_heading(rm.ped) - p.heading;
        rot_off = interp::remainder(delta, interp::K_TWO_PI).abs() > 2.0 / 57.29578;
    } else if !snap {
        let lim = 2.0 / 57.29578 * rot_scale;
        let full = 6.2831853 / 57.29578 * rot_scale;
        let off = |a: f32, b: f32| {
            let d = (a - b).abs() % full;
            d.min(full - d) > lim
        };
        rot_off = off(r_rot[0], p.rot[0] * rot_scale)
            || off(r_rot[1], p.rot[1] * rot_scale)
            || off(r_rot[2], p.heading * rot_scale);
    }
    if rot_off {
        rm.car_yaw_rate = 0.0;
        let local_tilted = r_rot[0].abs() >= 0.04 || r_rot[1].abs() >= 0.04;
        if flat && !keep_tilt && !local_tilted {
            let mut h = p.heading % 6.2831853;
            if h < 0.0 {
                h += 6.2831853;
            }
            host.set_entity_heading(rm.ped, h);
        } else {
            let set_pitch = if keep_tilt || flat {
                r_rot[0]
            } else {
                p.rot[0] * rot_scale
            };
            let set_roll = if keep_tilt || flat {
                r_rot[1]
            } else {
                p.rot[1] * rot_scale
            };
            host.set_entity_rotation(rm.ped, [set_pitch, set_roll, p.heading * rot_scale]);
        }
        rm.car.rot_set += 1;
    }
    let ride_max = (if rm.car_ride_h > 0.0 {
        rm.car_ride_h
    } else {
        0.82
    }) + 0.14;
    let settled = is_boat || wheels || dz.abs() < 0.15 || (near_ground && cur_agl <= ride_max);
    let still_bound_in = if grounded {
        settled && err_h < 0.3 && dz.abs() < 1.2
    } else {
        err < 0.3
    };
    let still_bound_out = if grounded {
        err_h < 0.6 && dz.abs() < 1.5
    } else {
        err < 0.6
    };
    if snap {
        rm.car_still = false;
    } else if rm.car_still {
        rm.car_still = pose_speed < 0.6 && still_bound_out;
    } else {
        rm.car_still = pose_speed < 0.3 && still_bound_in;
    }
    let still = rm.car_still;
    let mut arrest_drift = false;
    let mut vx = p.vel[0];
    let mut vy = p.vel[1];
    let mut vz = p.vel[2];
    if !snap {
        let mut pull = cfg.car_pull;
        if on_road && level && pose_horiz > 2.0 {
            pull = interp::bend_pull(pull, err_h, p.spin[2], frame, age, braking);
        }
        let mut cx = dx * pull;
        let mut cy = dy * pull;
        let c = (cx * cx + cy * cy).sqrt();
        if c > 12.0 {
            cx *= 12.0 / c;
            cy *= 12.0 / c;
        }
        vx += cx;
        vy += cy;
        let cur_vel = guarded_speed_vec(flow, host, rm.ped);
        let dt_real = if frame != 0 {
            (frame as f32 / 1000.0).clamp(0.004, 0.1)
        } else {
            0.033
        };
        let own_z = match cur_vel {
            Some(v) => v[2],
            None => {
                if frame != 0 {
                    (cur[2] - rm.car_prev_z) / dt_real
                } else {
                    0.0
                }
            }
        };
        if grounded {
            rm.car_air_since = 0;
            vz = own_z;
            let too_low = if rm.car_ride_h > 0.0 {
                rm.car_ride_h * 0.6
            } else {
                0.18
            };
            if cur_agl >= 0.0 && cur_agl < too_low && dz > 0.15 {
                vz = vz.max((dz * 2.0).min(1.5));
            }
            if cfg.car_lift > 0.0 && wheels && dz > 0.15 && dz <= 1.0 {
                vz += (dz * cfg.car_lift).clamp(0.0, 1.0);
            }
        } else {
            if rm.car_air_since == 0 {
                rm.car_air_since = now;
            }
            if is_boat
                || (rm.car_air_since != 0 && now.wrapping_sub(rm.car_air_since) > 500)
            {
                vz = p.vel[2] + (dz * pull).clamp(-6.0, 6.0);
                rm.car_air_n += 1;
            } else {
                vz = match cur_vel {
                    Some(v) => v[2],
                    None => own_z - 9.8 * dt_real,
                };
            }
        }
        if still && settling && cur_vel.is_some() && age < 125 {
            let cv = cur_vel.unwrap();
            let speed2 = cv[0] * cv[0] + cv[1] * cv[1];
            let limit = 0.3f32.max(pose_horiz + 0.05);
            arrest_drift = speed2 > limit * limit && speed2 < 4.0 * 4.0;
            vx = p.vel[0];
            vy = p.vel[1];
            vz = cv[2];
        }
    }
    let step = pose_horiz * (frame as f32 / 1000.0);
    let stopping = driven && wheels && small_gap && pose_speed < 0.6;
    if still || snap || moved > (if rm.car_carried { 0.03f32.max(0.5 * step) } else { 0.02 }) {
        if rm.car_carried {
            let why = if still {
                "it stands"
            } else if snap {
                "put back"
            } else {
                "it moves by itself"
            };
            host.log(format!("car {}: carried no more ({})", id, why));
        }
        rm.car_carried = false;
        rm.car_spot[0] = cur[0];
        rm.car_spot[1] = cur[1];
        rm.car_spot_at = now;
    } else if !rm.car_carried
        && stuck
        && distance2 > 20.0 * 20.0
        && vx.hypot(vy) > 0.3
        && (!stopping || now.wrapping_sub(rm.car_spot_at) >= 500)
    {
        rm.car_carried = true;
        host.log(format!(
            "car {}: does not move by itself: carried ({:.2} m off)",
            id, err_h
        ));
    }
    if rm.car_carried {
        let part = if driven && dz.abs() < 0.4 {
            interp::wake_fraction(err_h, pose_horiz, frame)
        } else {
            1.0
        };
        let next = if part < 1.0 {
            [
                cur[0] + part * dx,
                cur[1] + part * dy,
                cur[2] + part * dz,
            ]
        } else {
            [p.pos[0], p.pos[1], p.pos[2]]
        };
        host.set_entity_coords_no_offset(rm.ped, next);
        rm.car_spot[0] = next[0];
        rm.car_spot[1] = next[1];
        vx = p.vel[0];
        vy = p.vel[1];
        vz = p.vel[2];
        rm.car.carried += 1;
    }
    if !still || arrest_drift {
        host.set_entity_velocity(rm.ped, [vx, vy, vz]);
    }
    {
        let rn = host.entity_rotation(rm.ped);
        let yaw_now = rn[2] / rot_scale;
        if p.has_spin {
            rm.car.spin_n += 1;
            rm.car.yaw_sent += p.spin[2] as f64 * frame as f64 / 1000.0;
        }
        if rm.car_have_yaw && p.has_spin {
            rm.car.yaw_shown += interp::remainder(yaw_now - rm.car_prev_yaw, 6.2831853) as f64;
        }
        rm.car_prev_yaw = yaw_now;
        rm.car_have_yaw = true;
    }
    rm.car_prev_z = cur[2];
    rm.car_prev_t = now;
    rm.last_err = err;
    let agl = cur_agl;
    {
        let cs = &mut rm.car;
        cs.n += 1;
        cs.err_sum += err_h as f64;
        if err_h as f64 > cs.err_max {
            cs.err_max = err_h as f64;
        }
        cs.agl_sum += agl as f64;
        if agl as f64 > cs.agl_max {
            cs.agl_max = agl as f64;
        }
        cs.pose_agl_sum += (agl + dz) as f64;
        cs.speed_sum += (p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1]).sqrt() as f64;
        if wheels {
            cs.wheels += 1;
        }
        if still {
            cs.still += 1;
        }
    }
    if rm.car_since == 0 {
        rm.car_since = now;
    }
    if now.wrapping_sub(rm.car_since) >= 1000 && rm.car.n != 0 {
        {
            let r = host.entity_rotation(rm.ped);
            let heading = host.entity_heading(rm.ped);
            host.log(format!(
                "car {}: rot sent p/r/y {:.3}/{:.3}/{:.3} vs shown {:.3}/{:.3}/{:.3} (heading {:.3})",
                id, p.rot[0], p.rot[1], p.heading, r[0], r[1], r[2], heading
            ));
        }
        let speed = rm.car.speed_sum / rm.car.n as f64;
        {
            let cs = &rm.car;
            host.log(format!(
                "car {}: off its pose {:.2} m (max {:.2}) across, {:.2} m above our ground (max {:.2}), its pose {:.2} m; {} put back at once; {:.1} m/s; on all wheels {}%, left alone (still) {}%, rotation written {}%",
                id,
                cs.err_sum / cs.n as f64,
                cs.err_max,
                cs.agl_sum / cs.n as f64,
                cs.agl_max,
                cs.pose_agl_sum / cs.n as f64,
                cs.snaps,
                speed,
                cs.wheels * 100 / cs.n,
                cs.still * 100 / cs.n,
                cs.rot_set * 100 / cs.n
            ));
        }
        if rm.car.carried != 0 {
            host.log(format!(
                "car {}: carried {}% of frames",
                id,
                rm.car.carried * 100 / rm.car.n
            ));
        }
        if rm.car_air_n != 0 {
            host.log(format!(
                "car {}: height as its pose's {} frames (car_air=pose: {})",
                id,
                rm.car_air_n,
                if rm.car_boat == 1 {
                    "a boat"
                } else {
                    "off its wheels"
                }
            ));
        }
        if rm.car.spin_n != 0 {
            host.log(format!(
                "car {}: spin: its copy turned {:.3} rad, its pose's spin {:.3} rad",
                id, rm.car.yaw_shown, rm.car.yaw_sent
            ));
        }
        if !rm.timing.local_clock {
            host.log(format!(
                "car {}: drawn {:.0} ms past its newest pose, {:.0} ms behind the present (car_predict_ms {}); {} steps eased in, largest {:.1} m (error_blend_ms {})",
                id,
                rm.car.ahead_sum / rm.car.n as f64,
                rm.car.behind_sum / rm.car.n as f64,
                cfg.timing.car_predict_ms,
                rm.blend.blends.wrapping_sub(rm.car_blends_seen),
                rm.blend.largest,
                cfg.error_blend_ms
            ));
        }
        rm.car_blends_seen = rm.blend.blends;
        rm.blend.largest = 0.0;
        rm.car_air_n = 0;
        rm.car = CarStats::default();
        rm.car_since = now;
    }
}

fn set_state<H: Host>(host: &mut H, id: u16, e: &mut EntityLabel, st: &str, now: u64) {
    if e.state == st {
        return;
    }
    host.log(format!(
        "entity {} ({}): {} -> {}",
        id,
        if e.vehicle { "car" } else { &e.name },
        e.state,
        st
    ));
    e.state = st.to_string();
    e.state_since = now;
}

pub fn show_again<H: Host>(host: &mut H, id: u16, rm: &mut DriveRemote) {
    if !rm.hidden_no_car {
        return;
    }
    rm.hidden_no_car = false;
    host.set_entity_visible(rm.ped, true);
    host.set_entity_collision(rm.ped, true);
    host.log(format!("player {} ({}): shown again", id, rm.name));
    let t = host.now_ms();
    set_state(host, id, &mut rm.state, "made", t);
}

pub fn seat_ped<H: Host>(
    host: &mut H,
    cfg: &DriveConfig,
    id: u16,
    rm: &mut DriveRemote,
    now: u64,
) -> bool {
    let in_any = host.ped_in_any_vehicle(rm.ped);
    if rm.veh_net == 0 {
        show_again(host, id, rm);
        if !in_any {
            rm.leaving = 0;
            rm.kept_in = false;
            return false;
        }
        let getting_in = rm.have_motion
            && (rm.motion.bits & anim::MB_ENTERING) != 0
            && rm.motion.enter_net != 0
            && now.wrapping_sub(rm.motion_at) < 6000;
        if cfg.enter_keep && cfg.enter_anim && getting_in && rm.leaving == 0 {
            if !rm.kept_in {
                rm.kept_in = true;
                host.log(format!(
                    "enter anim: player {} ({}) sat down before its sender: left in until its VEHICLE node comes",
                    id, rm.name
                ));
            }
            return true;
        }
        rm.kept_in = false;
        if rm.leaving == 0 {
            host.task_leave_any_vehicle(rm.ped);
            rm.leaving = now;
        }
        return now.wrapping_sub(rm.leaving) < 2500;
    }
    rm.leaving = 0;
    let v = host.vehicle_for(rm.veh_net);
    if v == 0 {
        if !rm.hidden_no_car {
            rm.hidden_no_car = true;
            host.set_entity_visible(rm.ped, false);
            host.set_entity_collision(rm.ped, false);
            host.log(format!(
                "player {} ({}): in vehicle {}, which we have no copy of: hidden until it exists",
                id, rm.name, rm.veh_net
            ));
            let st = format!("hidden: no copy of car {}", rm.veh_net);
            set_state(host, id, &mut rm.state, &st, now);
        }
        let rt = remote_timing::render_time(host, &cfg.timing, &cfg.params, &rm.timing, now);
        if let Some(p) = remote_timing::pose_at(&cfg.timing, &rm.timing, rt) {
            host.set_entity_coords_no_offset(rm.ped, [p.pos[0], p.pos[1], p.pos[2]]);
        }
        return true;
    }
    show_again(host, id, rm);
    let in_now = host.ped_in_seat(v, i32::from(rm.seat));
    let jh = host.jack_hold();
    if jh.victim == id
        && jh.net == rm.veh_net
        && jh.seat == rm.seat
        && now < jh.until
        && in_now != rm.ped
    {
        return true;
    }
    if in_now != rm.ped && now.wrapping_sub(rm.last_seat_try) > 1000 {
        let first = rm.last_seat_try == 0;
        rm.last_seat_try = now;
        if in_now != 0 {
            if first {
                host.log(format!(
                    "player {} ({}): seat {} of vehicle {} is taken",
                    id, rm.name, rm.seat, rm.veh_net
                ));
            }
        } else {
            host.set_ped_into_vehicle(rm.ped, v, i32::from(rm.seat));
            host.log(format!(
                "player {} ({}): put in vehicle {}, seat {}",
                id, rm.name, rm.veh_net, rm.seat
            ));
        }
    }
    if in_now == rm.ped && rm.kind == wire::ENTITY_PLAYER {
        let aiming = rm.aiming
            && rm.weapon
            && rm.aim_at_when != 0
            && now.wrapping_sub(rm.aim_at_when) < 1500;
        host.driveby_remote(id, rm.ped, aiming, rm.aim_at, now);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct Mock {
        now: u64,
        explicit_shared: Option<u32>,
        speed: f32,
        exists: bool,
        coords: BTreeMap<u64, [f32; 3]>,
        height: f32,
        heading: f32,
        rotation: [f32; 3],
        wheels: bool,
        boat: bool,
        model: u64,
        bike_available: bool,
        bike_flag: Option<bool>,
        native_apply: bool,
        speed_vec: Option<[f32; 3]>,
        ground_result: Option<Option<f32>>,
        apply_force_ok: bool,
        seats: BTreeMap<(u64, i32), u64>,
        in_any: bool,
        vehicle_for: u64,
        my_id: i32,
        veh_infos: BTreeMap<u16, vehicle_owner::VehInfo>,
        jack: JackHold,
        remotes: Vec<SeatRemote>,
        logs: Vec<String>,
        coords_calls: Vec<(u64, [f32; 3])>,
        vel_calls: Vec<(u64, [f32; 3])>,
        heading_calls: Vec<(u64, f32)>,
        rot_calls: Vec<(u64, [f32; 3])>,
        visible_calls: Vec<(u64, bool)>,
        collision_calls: Vec<(u64, bool)>,
        force_calls: Vec<(u64, f32)>,
        leave_calls: Vec<u64>,
        into_calls: Vec<(u64, u64, i32)>,
        driveby_calls: Vec<(u16, u64, bool, [f32; 3], u64)>,
        ground_calls: Vec<[f32; 3]>,
        speed_calls: Vec<u64>,
        native_calls: Vec<u64>,
        weapon_ok: bool,
        weapon_calls: Vec<(u64, u64)>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                now: 0,
                explicit_shared: None,
                speed: 0.0,
                exists: true,
                coords: BTreeMap::new(),
                height: 0.5,
                heading: 0.0,
                rotation: [0.0; 3],
                wheels: true,
                boat: false,
                model: 1,
                bike_available: true,
                bike_flag: Some(false),
                native_apply: true,
                speed_vec: Some([0.0; 3]),
                ground_result: Some(None),
                apply_force_ok: true,
                seats: BTreeMap::new(),
                in_any: false,
                vehicle_for: 0,
                my_id: 1,
                veh_infos: BTreeMap::new(),
                jack: JackHold::default(),
                remotes: Vec::new(),
                logs: Vec::new(),
                coords_calls: Vec::new(),
                vel_calls: Vec::new(),
                heading_calls: Vec::new(),
                rot_calls: Vec::new(),
                visible_calls: Vec::new(),
                collision_calls: Vec::new(),
                force_calls: Vec::new(),
                leave_calls: Vec::new(),
                into_calls: Vec::new(),
                driveby_calls: Vec::new(),
                ground_calls: Vec::new(),
                speed_calls: Vec::new(),
                native_calls: Vec::new(),
                weapon_ok: true,
                weapon_calls: Vec::new(),
            }
        }
    }

    impl remote_timing::Host for Mock {
        fn shared_now(&mut self, now: u64) -> u32 {
            match self.explicit_shared {
                Some(v) => v,
                None => now as u32,
            }
        }
        fn entity_speed(&mut self, _net: u16) -> f32 {
            self.speed
        }
    }

    impl Host for Mock {
        fn does_entity_exist(&mut self, _entity: u64) -> bool {
            self.exists
        }
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.coords.get(&entity).copied().unwrap_or([0.0; 3])
        }
        fn entity_height_above_ground(&mut self, _entity: u64) -> f32 {
            self.height
        }
        fn entity_heading(&mut self, _entity: u64) -> f32 {
            self.heading
        }
        fn entity_rotation(&mut self, _entity: u64) -> [f32; 3] {
            self.rotation
        }
        fn set_entity_coords_no_offset(&mut self, entity: u64, pos: [f32; 3]) {
            self.coords_calls.push((entity, pos));
            self.coords.insert(entity, pos);
        }
        fn set_entity_heading(&mut self, entity: u64, heading: f32) {
            self.heading_calls.push((entity, heading));
            self.heading = heading;
        }
        fn set_entity_rotation(&mut self, entity: u64, rot: [f32; 3]) {
            self.rot_calls.push((entity, rot));
            self.rotation = rot;
        }
        fn set_entity_velocity(&mut self, entity: u64, vel: [f32; 3]) {
            self.vel_calls.push((entity, vel));
        }
        fn set_entity_visible(&mut self, entity: u64, visible: bool) {
            self.visible_calls.push((entity, visible));
        }
        fn set_entity_collision(&mut self, entity: u64, collide: bool) {
            self.collision_calls.push((entity, collide));
        }
        fn is_vehicle_on_all_wheels(&mut self, _vehicle: u64) -> bool {
            self.wheels
        }
        fn is_model_a_boat(&mut self, _model: u64) -> bool {
            self.boat
        }
        fn model_of(&mut self, _entity: u64) -> u64 {
            self.model
        }
        fn native_exists(&mut self, hash: u64) -> bool {
            self.native_calls.push(hash);
            if hash == K_BIKE_NATIVE {
                self.bike_available
            } else if hash == K_APPLY_FORCE {
                self.native_apply
            } else {
                false
            }
        }
        fn model_flag(&mut self, hash: u64, _model: u64) -> Option<bool> {
            if hash == K_BIKE_NATIVE {
                self.bike_flag
            } else {
                None
            }
        }
        fn speed_vec_native(&mut self, entity: u64) -> Result<[f32; 3], ()> {
            self.speed_calls.push(entity);
            match self.speed_vec {
                Some(v) => Ok(v),
                None => Err(()),
            }
        }
        fn ground_z_native(&mut self, pos: [f32; 3]) -> Result<Option<f32>, ()> {
            self.ground_calls.push(pos);
            match self.ground_result {
                Some(v) => Ok(v),
                None => Err(()),
            }
        }
        fn apply_turn_force(&mut self, car: u64, amount: f32) -> bool {
            self.force_calls.push((car, amount));
            self.apply_force_ok
        }
        fn remotes(&mut self) -> Vec<SeatRemote> {
            self.remotes.clone()
        }
        fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64 {
            self.seats.get(&(vehicle, seat)).copied().unwrap_or(0)
        }
        fn ped_in_any_vehicle(&mut self, _ped: u64) -> bool {
            self.in_any
        }
        fn vehicle_for(&mut self, _net: u16) -> u64 {
            self.vehicle_for
        }
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn veh_info(&mut self, net: u16) -> Option<vehicle_owner::VehInfo> {
            self.veh_infos.get(&net).cloned()
        }
        fn jack_hold(&mut self) -> JackHold {
            self.jack
        }
        fn task_leave_any_vehicle(&mut self, ped: u64) {
            self.leave_calls.push(ped);
        }
        fn set_ped_into_vehicle(&mut self, ped: u64, vehicle: u64, seat: i32) {
            self.into_calls.push((ped, vehicle, seat));
        }
        fn driveby_remote(&mut self, id: u16, ped: u64, aiming: bool, at: [f32; 3], now: u64) {
            self.driveby_calls.push((id, ped, aiming, at, now));
        }
        fn set_current_ped_weapon(&mut self, ped: u64, weapon: u64) -> bool {
            self.weapon_calls.push((ped, weapon));
            self.weapon_ok
        }
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn cfg() -> DriveConfig {
        let mut c = DriveConfig::default();
        c.timing.delay_ms = 0;
        c.timing.mirror_delay_ms = 0;
        c.timing.adaptive_delay = false;
        c.error_blend_ms = 0;
        c.car_snap_lift = 0.0;
        c.car_snap_lift_moving = 0.0;
        c.car_lift = 0.0;
        c
    }

    fn base_remote() -> DriveRemote {
        let mut rm = DriveRemote::default();
        rm.ped = 555;
        rm.kind = wire::ENTITY_PLAYER;
        rm.spawned = true;
        rm.spawned_model = 1;
        rm.name = "bob".to_string();
        rm.state = EntityLabel {
            vehicle: false,
            name: "bob".to_string(),
            state: "made".to_string(),
            state_since: 0,
        };
        rm
    }

    fn sample(
        t: u32,
        pos: [f32; 3],
        heading: f32,
        vel: [f32; 3],
        rot: [f32; 2],
        spin: Option<f32>,
    ) -> (u32, wire::Pose) {
        (
            t,
            wire::Pose {
                pos,
                heading,
                vel,
                flags: 0,
                rot,
                has_spin: spin.is_some(),
                spin: [0.0, 0.0, spin.unwrap_or(0.0)],
            },
        )
    }

    fn info(owner: u16, seats: &[(i8, u16)]) -> vehicle_owner::VehInfo {
        let mut map = BTreeMap::new();
        for (seat, ped) in seats {
            map.insert(*seat, *ped);
        }
        vehicle_owner::VehInfo {
            owner,
            epoch: 1,
            seats: map,
        }
    }

    #[test]
    fn car_time_respects_local_clock_empty_history_cap_and_rt() {
        let mut h = Mock::new();
        let mut c = cfg();
        let mut rm = base_remote();
        rm.timing.local_clock = true;
        h.explicit_shared = Some(50);
        assert_eq!(car_time(&mut h, &c, &rm, 1000), 1000);
        rm.timing.local_clock = false;
        assert_eq!(car_time(&mut h, &c, &rm, 1000), 50);

        rm.timing.samples.push_back(sample(100, [0.0; 3], 0.0, [0.0; 3], [0.0; 2], None));
        c.timing.delay_ms = 50;
        h.explicit_shared = Some(1000);
        assert_eq!(car_time(&mut h, &c, &rm, 2000), 950);

        c.timing.delay_ms = 700;
        assert_eq!(car_time(&mut h, &c, &rm, 2000), 400);

        c.timing.delay_ms = 50;
        h.explicit_shared = Some(350);
        assert_eq!(car_time(&mut h, &c, &rm, 2000), 350);
    }

    #[test]
    fn guarded_natives_log_once_and_latch_faults() {
        let mut h = Mock::new();
        let mut flow = DriveFlow::default();
        h.speed_vec = Some([1.0, 2.0, 3.0]);
        assert_eq!(guarded_speed_vec(&mut flow, &mut h, 7), Some([1.0, 2.0, 3.0]));
        assert_eq!(guarded_speed_vec(&mut flow, &mut h, 7), Some([1.0, 2.0, 3.0]));
        assert_eq!(flow.speed_vec_state, 1);
        assert_eq!(h.speed_calls.len(), 2);
        assert_eq!(
            h.logs,
            vec!["vehicle: GET_ENTITY_SPEED_VECTOR ok (using physics velocity)"]
        );

        let mut h2 = Mock::new();
        let mut flow2 = DriveFlow::default();
        h2.speed_vec = None;
        assert_eq!(guarded_speed_vec(&mut flow2, &mut h2, 7), None);
        assert_eq!(guarded_speed_vec(&mut flow2, &mut h2, 7), None);
        assert_eq!(flow2.speed_vec_state, -1);
        assert_eq!(h2.speed_calls.len(), 1);
        assert_eq!(
            h2.logs,
            vec!["vehicle: GET_ENTITY_SPEED_VECTOR faulted: falling back"]
        );

        let mut h3 = Mock::new();
        let mut flow3 = DriveFlow::default();
        h3.speed_vec = None;
        assert_eq!(guarded_ped_velocity(&mut flow3, &mut h3, 9), None);
        assert_eq!(guarded_ped_velocity(&mut flow3, &mut h3, 9), None);
        assert!(flow3.ped_vel_faulted);
        assert_eq!(h3.speed_calls.len(), 1);
        assert_eq!(
            h3.logs,
            vec!["jump: GET_ENTITY_SPEED_VECTOR faulted on a ped"]
        );
        h3.speed_vec = Some([4.0, 5.0, 6.0]);
        assert_eq!(guarded_ped_velocity(&mut DriveFlow::default(), &mut h3, 9), Some([4.0, 5.0, 6.0]));

        let mut h4 = Mock::new();
        let mut flow4 = DriveFlow::default();
        h4.ground_result = Some(Some(4.5));
        assert_eq!(guarded_ground_z(&mut flow4, &mut h4, 1.0, 2.0, 3.0), Some(4.5));
        assert_eq!(guarded_ground_z(&mut flow4, &mut h4, 1.0, 2.0, 3.0), Some(4.5));
        assert_eq!(flow4.ground_state, 1);
        assert_eq!(h4.ground_calls, vec![[1.0, 2.0, 3.0], [1.0, 2.0, 3.0]]);
        assert_eq!(
            h4.logs,
            vec!["vehicle: GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD ok"]
        );

        let mut h5 = Mock::new();
        let mut flow5 = DriveFlow::default();
        assert_eq!(guarded_ground_z(&mut flow5, &mut h5, 1.0, 2.0, 3.0), None);
        assert_eq!(flow5.ground_state, 1);
        assert_eq!(
            h5.logs,
            vec!["vehicle: GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD ok"]
        );

        let mut h6 = Mock::new();
        let mut flow6 = DriveFlow::default();
        h6.ground_result = None;
        assert_eq!(guarded_ground_z(&mut flow6, &mut h6, 1.0, 2.0, 3.0), None);
        assert_eq!(guarded_ground_z(&mut flow6, &mut h6, 1.0, 2.0, 3.0), None);
        assert_eq!(flow6.ground_state, -1);
        assert_eq!(h6.ground_calls.len(), 1);
        assert_eq!(
            h6.logs,
            vec!["vehicle: GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD faulted: falling back"]
        );

        let mut h7 = Mock::new();
        let mut flow7 = DriveFlow::default();
        h7.native_apply = false;
        assert!(!apply_turn_impulse(&mut flow7, &mut h7, 42, 1.5));
        assert!(!apply_turn_impulse(&mut flow7, &mut h7, 42, 1.5));
        assert_eq!(flow7.apply_force, 0);
        assert!(h7.force_calls.is_empty());
        assert_eq!(h7.native_calls, vec![K_APPLY_FORCE]);

        let mut h8 = Mock::new();
        let mut flow8 = DriveFlow::default();
        assert!(apply_turn_impulse(&mut flow8, &mut h8, 42, 0.0));
        assert!(h8.force_calls.is_empty());
        assert!(apply_turn_impulse(&mut flow8, &mut h8, 42, 1.5));
        assert_eq!(h8.force_calls, vec![(42u64, 1.5)]);

        let mut h9 = Mock::new();
        let mut flow9 = DriveFlow::default();
        h9.apply_force_ok = false;
        assert!(!apply_turn_impulse(&mut flow9, &mut h9, 42, 2.0));
        assert_eq!(flow9.apply_force, 0);
        assert!(!apply_turn_impulse(&mut flow9, &mut h9, 42, 2.0));
        assert_eq!(h9.force_calls.len(), 1);
        assert_eq!(
            h9.logs,
            vec!["car: APPLY_FORCE_TO_ENTITY faulted (guarded), turning by rotation alone"]
        );
    }

    #[test]
    fn can_assist_turn_checks_native_and_bike_flag() {
        let mut h = Mock::new();
        assert!(!can_assist_turn(&mut h, 0));
        assert!(h.native_calls.is_empty());
        h.bike_available = false;
        assert!(!can_assist_turn(&mut h, 5));
        h.bike_available = true;
        h.bike_flag = Some(true);
        assert!(!can_assist_turn(&mut h, 5));
        h.bike_flag = Some(false);
        assert!(can_assist_turn(&mut h, 5));
        h.bike_flag = None;
        assert!(!can_assist_turn(&mut h, 5));
        assert_eq!(h.native_calls, vec![K_BIKE_NATIVE; 4]);
    }

    #[test]
    fn remote_driver_requires_known_owner_and_matching_seat() {
        let mut h = Mock::new();
        h.my_id = 1;
        assert!(!remote_driver(&mut h, 5));
        h.veh_infos.insert(5, info(0, &[(-1, 0)]));
        assert!(!remote_driver(&mut h, 5));
        h.veh_infos.insert(5, info(1, &[(-1, 1)]));
        assert!(!remote_driver(&mut h, 5));
        h.veh_infos.insert(5, info(7, &[(0, 7)]));
        assert!(!remote_driver(&mut h, 5));
        h.veh_infos.insert(5, info(7, &[(-1, 8)]));
        assert!(!remote_driver(&mut h, 5));
        h.veh_infos.insert(5, info(7, &[(-1, 7)]));
        assert!(remote_driver(&mut h, 5));
        h.my_id = -1;
        assert!(!remote_driver(&mut h, 5));
    }

    #[test]
    fn drive_vehicle_absent_copy_resets_and_retries_in_second() {
        let mut h = Mock::new();
        h.exists = false;
        let mut flow = DriveFlow::default();
        let c = cfg();
        let mut rm = base_remote();
        rm.next_spawn_try = 5;
        drive_vehicle(&mut h, &mut flow, &c, 5, &mut rm, 5000, [0.0; 3]);
        assert_eq!(rm.ped, 0);
        assert!(!rm.spawned);
        assert_eq!(rm.next_spawn_try, 6000);
        assert_eq!(
            h.logs,
            vec!["vehicle 5: the game removed our copy; creating it again"]
        );
        assert!(h.coords_calls.is_empty());
    }

    #[test]
    fn drive_vehicle_snaps_with_ground_lift_moving_lift_and_boat() {
        let mut h = Mock::new();
        let mut flow = DriveFlow::default();
        let c = cfg();
        let mut rm = base_remote();
        h.coords.insert(555, [1.0, 2.0, 0.5]);
        h.ground_result = Some(Some(0.1));
        rm.timing
            .samples
            .push_back(sample(1000, [1.0, 2.0, 0.5], 0.5, [0.0; 3], [0.0; 2], None));
        drive_vehicle(&mut h, &mut flow, &c, 5, &mut rm, 1000, [0.0; 3]);
        assert_eq!(h.coords_calls.len(), 1);
        assert_eq!(h.coords_calls[0].0, 555);
        assert_eq!((h.coords_calls[0].1[0], h.coords_calls[0].1[1]), (1.0, 2.0));
        assert!((h.coords_calls[0].1[2] - 0.64).abs() < 1e-5);
        assert_eq!(rm.car_ride_h, 0.5);
        assert!(rm.car_placed);
        assert_eq!(rm.car_boat, 0);
        assert!(rm.car_can_turn);
        assert_eq!(rm.car.rot_set, 1);
        assert_eq!(rm.car.snaps, 0);
        assert_eq!(
            h.logs,
            vec!["vehicle: GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD ok"]
        );
        assert_eq!(h.rot_calls, vec![(555u64, [0.0, 0.0, 0.5])]);

        let mut h2 = Mock::new();
        let mut flow2 = DriveFlow::default();
        let mut c2 = cfg();
        c2.car_snap_lift_moving = 0.05;
        let mut rm2 = base_remote();
        rm2.timing
            .samples
            .push_back(sample(1000, [0.0, 0.0, 1.0], 0.0, [5.0, 0.0, 0.0], [0.0; 2], None));
        drive_vehicle(&mut h2, &mut flow2, &c2, 5, &mut rm2, 1000, [0.0; 3]);
        assert_eq!(h2.coords_calls, vec![(555u64, [0.0, 0.0, 1.05])]);
        assert_eq!(rm2.car_boat, 0);
        rm2.car_boat = 0;
        h2.coords.insert(555, [0.0, 0.0, 1.05]);
        rm2.timing
            .samples
            .push_back(sample(1500, [20.0, 0.0, 1.0], 0.0, [0.0; 3], [0.0; 2], None));
        drive_vehicle(&mut h2, &mut flow2, &c2, 5, &mut rm2, 1500, [0.0; 3]);
        assert_eq!(h2.coords_calls[1].0, 555);
        assert_eq!(h2.coords_calls[1].1[0], 20.0);
        assert!((h2.coords_calls[1].1[2] - 1.0).abs() < 1e-5);
        assert_eq!(rm2.car.snaps, 1);

        let mut h3 = Mock::new();
        let mut flow3 = DriveFlow::default();
        let mut rm3 = base_remote();
        h3.boat = true;
        rm3.timing
            .samples
            .push_back(sample(1000, [0.0, 0.0, 0.5], 0.0, [0.0; 3], [0.0; 2], None));
        drive_vehicle(&mut h3, &mut flow3, &c, 5, &mut rm3, 1000, [0.0; 3]);
        assert_eq!(rm3.car_boat, 1);
        assert!(!rm3.car_can_turn);
        assert!(h3.ground_calls.is_empty());
        assert_eq!(h3.coords_calls, vec![(555u64, [0.0, 0.0, 0.5])]);
        assert!(h3.logs.is_empty());
    }

    #[test]
    fn drive_vehicle_writes_velocity_and_logs_second_stats() {
        let mut h = Mock::new();
        let mut flow = DriveFlow::default();
        let c = cfg();
        let mut rm = base_remote();
        h.coords.insert(555, [0.0, 0.0, 0.5]);
        rm.timing
            .samples
            .push_back(sample(1000, [0.0, 0.0, 0.5], 0.0, [0.0; 3], [0.0; 2], None));
        drive_vehicle(&mut h, &mut flow, &c, 5, &mut rm, 1000, [0.0; 3]);
        assert_eq!(h.vel_calls, vec![(555u64, [0.0, 0.0, 0.0])]);
        assert_eq!(rm.car_placed, true);
        assert!(!rm.car_still);
        assert_eq!(rm.car_since, 1000);
        assert_eq!(rm.car.n, 1);

        rm.timing
            .samples
            .push_back(sample(2000, [0.0, 0.0, 0.5], 0.0, [0.0; 3], [0.0; 2], None));
        drive_vehicle(&mut h, &mut flow, &c, 5, &mut rm, 2000, [0.0; 3]);
        assert_eq!(h.vel_calls.len(), 1);
        assert_eq!(h.coords_calls.len(), 1);
        assert_eq!(h.rot_calls.len(), 1);
        assert!(rm.car_still);
        assert_eq!(rm.car_since, 2000);
        assert_eq!(rm.car.n, 0);
        assert_eq!(
            h.logs,
            vec![
                "vehicle: GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD ok",
                "vehicle: GET_ENTITY_SPEED_VECTOR ok (using physics velocity)",
                "car 5: rot sent p/r/y 0.000/0.000/0.000 vs shown 0.000/0.000/0.000 (heading 0.000)",
                "car 5: off its pose 0.00 m (max 0.00) across, 0.50 m above our ground (max 0.50), its pose 0.50 m; 0 put back at once; 0.0 m/s; on all wheels 100%, left alone (still) 50%, rotation written 50%",
                "car 5: drawn 0 ms past its newest pose, 0 ms behind the present (car_predict_ms 300); 0 steps eased in, largest 0.0 m (error_blend_ms 0)",
            ]
        );
    }

    #[test]
    fn drive_vehicle_updates_mirror_car_stats_and_driver_seat() {
        let mut h = Mock::new();
        let mut flow = DriveFlow::default();
        let mut c = cfg();
        c.observe = true;
        let mut rm = base_remote();
        h.coords.insert(555, [0.0, 0.0, 1.0]);
        h.height = 1.0;
        h.remotes.push(SeatRemote {
            kind: wire::ENTITY_PLAYER,
            veh_net: 5,
            seat: -1,
            spawned: true,
            ped: 777,
        });
        h.seats.insert((555, -1), 777);
        rm.timing
            .samples
            .push_back(sample(1000, [3.0, 0.0, 0.0], 0.0, [0.0; 3], [0.0; 2], None));
        drive_vehicle(&mut h, &mut flow, &c, 5, &mut rm, 1000, [0.0; 3]);
        let err = 10.0f64.sqrt();
        assert_eq!(flow.mstats.car_n, 1);
        assert!((flow.mstats.car_err_sum - err).abs() < 1e-4);
        assert!((flow.mstats.car_err_max - err).abs() < 1e-4);
        assert!((flow.mstats.car_rise_max - 1.0).abs() < 1e-4);
        assert_eq!(flow.mstats.car_driver_n, 1);
        assert_eq!(flow.mstats.car_driver_in, 1);
        assert_eq!(flow.mtotal, flow.mstats);

        let mut h2 = Mock::new();
        let mut flow2 = DriveFlow::default();
        let mut rm2 = base_remote();
        h2.coords.insert(555, [0.0, 0.0, 1.0]);
        h2.remotes.push(SeatRemote {
            kind: wire::ENTITY_PLAYER,
            veh_net: 6,
            seat: 0,
            spawned: true,
            ped: 777,
        });
        rm2.timing
            .samples
            .push_back(sample(1000, [0.0, 0.0, 1.0], 0.0, [0.0; 3], [0.0; 2], None));
        drive_vehicle(&mut h2, &mut flow2, &c, 5, &mut rm2, 1000, [0.0; 3]);
        assert_eq!(flow2.mstats.car_n, 1);
        assert_eq!(flow2.mstats.car_err_sum, 0.0);
        assert_eq!(flow2.mstats.car_driver_n, 0);
        assert_eq!(flow2.mstats.car_driver_in, 0);
    }

    #[test]
    fn drive_vehicle_carried_wake_and_release_logs() {
        let mut h = Mock::new();
        let mut flow = DriveFlow::default();
        let c = cfg();
        let mut rm = base_remote();
        rm.car_placed = true;
        rm.car_can_turn = true;
        rm.car_boat = 0;
        rm.car_prev_t = 967;
        rm.car_spot = [30.0, 0.0];
        rm.car_spot_at = 0;
        h.coords.insert(555, [30.0, 0.0, 0.5]);
        h.explicit_shared = Some(1000);
        rm.timing
            .samples
            .push_back(sample(1000, [30.0, 0.0, 0.5], 0.0, [5.0, 0.0, 0.0], [0.0; 2], None));
        drive_vehicle(&mut h, &mut flow, &c, 5, &mut rm, 1000, [0.0; 3]);
        assert!(rm.car_carried);
        assert_eq!(h.coords_calls, vec![(555u64, [30.0, 0.0, 0.5])]);
        assert_eq!(h.vel_calls, vec![(555u64, [5.0, 0.0, 0.0])]);
        assert_eq!(rm.car.carried, 1);
        assert_eq!(
            h.logs,
            vec![
                "vehicle: GET_ENTITY_SPEED_VECTOR ok (using physics velocity)",
                "car 5: does not move by itself: carried (0.00 m off)",
            ]
        );

        h.veh_infos.insert(5, info(7, &[(-1, 7)]));
        h.my_id = 1;
        rm.car_prev_t = 1033;
        rm.car_carried = true;
        h.coords.insert(555, [30.0, 0.0, 0.5]);
        h.explicit_shared = Some(1100);
        rm.timing.samples.clear();
        rm.timing
            .samples
            .push_back(sample(1100, [30.5, 0.0, 0.5], 0.0, [5.0, 0.0, 0.0], [0.0; 2], Some(0.0)));
        drive_vehicle(&mut h, &mut flow, &c, 5, &mut rm, 1100, [0.0; 3]);
        let calls = h.coords_calls.len();
        assert_eq!(calls, 2);
        let next = h.coords_calls[1].1;
        assert!((next[0] - (30.0 + 0.69 * 0.5)).abs() < 1e-4);
        assert_eq!((next[1], next[2]), (0.0, 0.5));
        assert_eq!(rm.car.carried, 2);
        assert!(rm.car_carried);

        rm.car_prev_t = 1100;
        h.coords.insert(555, next);
        h.explicit_shared = Some(1200);
        rm.timing.samples.clear();
        rm.timing
            .samples
            .push_back(sample(1200, next, 0.0, [0.0; 3], [0.0; 2], None));
        drive_vehicle(&mut h, &mut flow, &c, 5, &mut rm, 1200, [0.0; 3]);
        assert!(!rm.car_carried);
        assert!(rm.car_still);
        assert_eq!(h.coords_calls.len(), 2);
        assert_eq!(h.logs.last().unwrap(), "car 5: carried no more (it stands)");

        let mut h2 = Mock::new();
        let mut flow2 = DriveFlow::default();
        let mut rm2 = base_remote();
        rm2.car_carried = true;
        rm2.timing
            .samples
            .push_back(sample(1000, [0.0, 0.0, 0.5], 0.0, [0.0; 3], [0.0; 2], None));
        drive_vehicle(&mut h2, &mut flow2, &c, 5, &mut rm2, 1000, [0.0; 3]);
        assert!(!rm2.car_carried);
        assert_eq!(
            h2.logs,
            vec![
                "vehicle: GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD ok",
                "car 5: carried no more (put back)",
            ]
        );

        let mut h3 = Mock::new();
        let mut flow3 = DriveFlow::default();
        let mut rm3 = base_remote();
        rm3.car_carried = true;
        rm3.car_placed = true;
        rm3.car_boat = 0;
        rm3.car_spot = [0.0, 0.0];
        rm3.car_spot_at = 0;
        h3.coords.insert(555, [1.0, 0.0, 0.5]);
        rm3.timing
            .samples
            .push_back(sample(1000, [1.0, 0.0, 0.5], 0.0, [1.0, 0.0, 0.0], [0.0; 2], None));
        drive_vehicle(&mut h3, &mut flow3, &c, 5, &mut rm3, 1000, [0.0; 3]);
        assert!(!rm3.car_carried);
        assert_eq!(
            h3.logs,
            vec![
                "vehicle: GET_ENTITY_SPEED_VECTOR ok (using physics velocity)",
                "car 5: carried no more (it moves by itself)",
            ]
        );
    }

    #[test]
    fn show_again_restores_visibility_and_logs_state_once() {
        let mut h = Mock::new();
        h.now = 1000;
        let mut rm = base_remote();
        rm.hidden_no_car = true;
        rm.state.state = "hidden: no copy of car 7".to_string();
        rm.state.state_since = 5;
        show_again(&mut h, 4, &mut rm);
        assert!(!rm.hidden_no_car);
        assert_eq!(h.visible_calls, vec![(555u64, true)]);
        assert_eq!(h.collision_calls, vec![(555u64, true)]);
        assert_eq!(
            h.logs,
            vec![
                "player 4 (bob): shown again",
                "entity 4 (bob): hidden: no copy of car 7 -> made",
            ]
        );
        assert_eq!(rm.state.state, "made");
        assert_eq!(rm.state.state_since, 1000);
        show_again(&mut h, 4, &mut rm);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(h.visible_calls.len(), 1);
    }

    #[test]
    fn seat_ped_no_vehicle_leave_keep_and_timeout() {
        let mut h = Mock::new();
        let c = cfg();
        let mut rm = base_remote();
        rm.veh_net = 0;
        assert!(!seat_ped(&mut h, &c, 4, &mut rm, 1000));
        assert!(h.leave_calls.is_empty());
        assert_eq!(rm.leaving, 0);
        assert!(!rm.kept_in);

        let mut h2 = Mock::new();
        let mut rm2 = base_remote();
        rm2.veh_net = 0;
        h2.in_any = true;
        assert!(seat_ped(&mut h2, &c, 4, &mut rm2, 1000));
        assert_eq!(h2.leave_calls, vec![555u64]);
        assert_eq!(rm2.leaving, 1000);
        assert!(seat_ped(&mut h2, &c, 4, &mut rm2, 3499));
        assert_eq!(h2.leave_calls.len(), 1);
        assert!(!seat_ped(&mut h2, &c, 4, &mut rm2, 3500));

        let mut h3 = Mock::new();
        let mut rm3 = base_remote();
        rm3.veh_net = 0;
        rm3.have_motion = true;
        rm3.motion.bits = anim::MB_ENTERING;
        rm3.motion.enter_net = 9;
        rm3.motion_at = 1000;
        h3.in_any = true;
        assert!(seat_ped(&mut h3, &c, 4, &mut rm3, 2000));
        assert!(rm3.kept_in);
        assert!(h3.leave_calls.is_empty());
        assert_eq!(
            h3.logs,
            vec!["enter anim: player 4 (bob) sat down before its sender: left in until its VEHICLE node comes"]
        );
        assert!(seat_ped(&mut h3, &c, 4, &mut rm3, 2100));
        assert_eq!(h3.logs.len(), 1);

        let mut c_off = cfg();
        c_off.enter_keep = false;
        assert!(seat_ped(&mut h3, &c_off, 4, &mut rm3, 2200));
        assert!(!rm3.kept_in);
        assert_eq!(h3.leave_calls, vec![555u64]);
        assert_eq!(rm3.leaving, 2200);

        let mut h4 = Mock::new();
        let mut rm4 = base_remote();
        rm4.veh_net = 0;
        rm4.have_motion = true;
        rm4.motion.bits = anim::MB_ENTERING;
        rm4.motion.enter_net = 9;
        rm4.motion_at = 1000;
        h4.in_any = true;
        assert!(seat_ped(&mut h4, &c, 4, &mut rm4, 7000));
        assert!(!rm4.kept_in);
        assert_eq!(h4.leave_calls, vec![555u64]);
        assert_eq!(rm4.leaving, 7000);
    }

    #[test]
    fn seat_ped_hides_without_vehicle_copy_then_places_and_drives_by() {
        let mut h = Mock::new();
        let c = cfg();
        let mut rm = base_remote();
        rm.veh_net = 7;
        rm.seat = 0;
        rm.state.state = "made".to_string();
        rm.timing
            .samples
            .push_back(sample(1000, [2.0, 3.0, 4.0], 0.0, [0.0; 3], [0.0; 2], None));
        assert!(seat_ped(&mut h, &c, 4, &mut rm, 1000));
        assert!(rm.hidden_no_car);
        assert_eq!(h.visible_calls, vec![(555u64, false)]);
        assert_eq!(h.collision_calls, vec![(555u64, false)]);
        assert_eq!(h.coords_calls, vec![(555u64, [2.0, 3.0, 4.0])]);
        assert_eq!(
            h.logs,
            vec![
                "player 4 (bob): in vehicle 7, which we have no copy of: hidden until it exists",
                "entity 4 (bob): made -> hidden: no copy of car 7",
            ]
        );
        assert_eq!(rm.state.state, "hidden: no copy of car 7");
        assert_eq!(rm.state.state_since, 1000);
        h.logs.clear();
        rm.timing
            .samples
            .push_back(sample(1500, [5.0, 6.0, 7.0], 0.0, [0.0; 3], [0.0; 2], None));
        assert!(seat_ped(&mut h, &c, 4, &mut rm, 1500));
        assert!(h.logs.is_empty());
        assert_eq!(h.coords_calls[1], (555u64, [5.0, 6.0, 7.0]));
        assert_eq!(h.visible_calls.len(), 1);

        h.vehicle_for = 888;
        h.now = 3000;
        assert!(seat_ped(&mut h, &c, 4, &mut rm, 3000));
        assert!(!rm.hidden_no_car);
        assert_eq!(h.visible_calls[1], (555u64, true));
        assert_eq!(h.collision_calls[1], (555u64, true));
        assert_eq!(
            h.logs,
            vec![
                "player 4 (bob): shown again",
                "entity 4 (bob): hidden: no copy of car 7 -> made",
                "player 4 (bob): put in vehicle 7, seat 0",
            ]
        );
        assert_eq!(h.into_calls, vec![(555u64, 888u64, 0)]);
        assert_eq!(rm.last_seat_try, 3000);
        assert!(h.driveby_calls.is_empty());

        h.seats.insert((888, 0), 555);
        rm.aiming = true;
        rm.weapon = true;
        rm.aim_at = [1.0, 2.0, 3.0];
        rm.aim_at_when = 2000;
        assert!(seat_ped(&mut h, &c, 4, &mut rm, 3000));
        assert_eq!(
            h.driveby_calls,
            vec![(4u16, 555u64, true, [1.0, 2.0, 3.0], 3000u64)]
        );
        assert!(seat_ped(&mut h, &c, 4, &mut rm, 3500));
        assert_eq!(h.driveby_calls[1].2, false);
        rm.kind = wire::ENTITY_VEHICLE;
        assert!(seat_ped(&mut h, &c, 4, &mut rm, 3600));
        assert_eq!(h.driveby_calls.len(), 2);
    }

    #[test]
    fn guarded_set_weapon_passes_through_and_reports_fault() {
        let mut h = Mock::new();
        assert!(guarded_set_weapon(&mut h, 555, K_SET_CURRENT_PED_WEAPON));
        h.weapon_ok = false;
        assert!(!guarded_set_weapon(&mut h, 556, 0x22));
        assert_eq!(
            h.weapon_calls,
            vec![
                (555u64, K_SET_CURRENT_PED_WEAPON),
                (556u64, 0x22u64),
            ]
        );
    }

    #[test]
    fn seat_ped_taken_jack_hold_and_seat_retry_interval() {
        let mut h = Mock::new();
        let c = cfg();
        h.vehicle_for = 888;
        h.seats.insert((888, 0), 999);
        let mut rm = base_remote();
        rm.veh_net = 7;
        rm.seat = 0;
        assert!(seat_ped(&mut h, &c, 4, &mut rm, 2000));
        assert!(h.into_calls.is_empty());
        assert_eq!(rm.last_seat_try, 2000);
        assert_eq!(h.logs, vec!["player 4 (bob): seat 0 of vehicle 7 is taken"]);
        h.logs.clear();
        assert!(seat_ped(&mut h, &c, 4, &mut rm, 3000));
        assert!(h.logs.is_empty());
        assert_eq!(rm.last_seat_try, 2000);
        assert!(seat_ped(&mut h, &c, 4, &mut rm, 3001));
        assert!(h.logs.is_empty());
        assert_eq!(rm.last_seat_try, 3001);
        assert!(h.into_calls.is_empty());

        let mut h2 = Mock::new();
        h2.vehicle_for = 888;
        h2.seats.insert((888, 0), 999);
        h2.jack = JackHold {
            net: 7,
            seat: 0,
            victim: 4,
            until: 5000,
        };
        let mut rm2 = base_remote();
        rm2.veh_net = 7;
        rm2.seat = 0;
        rm2.last_seat_try = 1500;
        assert!(seat_ped(&mut h2, &c, 4, &mut rm2, 4500));
        assert_eq!(rm2.last_seat_try, 1500);
        assert!(h2.logs.is_empty());
        assert!(seat_ped(&mut h2, &c, 4, &mut rm2, 5000));
        assert_eq!(rm2.last_seat_try, 5000);
    }
}
