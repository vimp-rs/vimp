use std::collections::VecDeque;

pub const K_MOTION_COUNT: usize = 13;

pub const M_IDLE: u8 = 0;
pub const M_WALK: u8 = 1;
pub const M_RUN: u8 = 2;
pub const M_SPRINT: u8 = 3;
pub const M_JUMP: u8 = 4;
pub const M_FALL: u8 = 5;
pub const M_SWIM: u8 = 6;
pub const M_CLIMB: u8 = 7;
pub const M_RAGDOLL: u8 = 8;
pub const M_COVER: u8 = 9;
pub const M_VEHICLE: u8 = 10;
pub const M_DEAD: u8 = 11;
pub const M_PARACHUTE: u8 = 12;

pub const MB_DUCK: u8 = 1;
pub const MB_ENTERING: u8 = 2;
pub const MB_INJURED: u8 = 4;
pub const MB_CHUTE_OPEN: u8 = 8;
pub const MB_LADDER: u8 = 16;
pub const MB_UNDER: u8 = 32;
pub const MB_LEAVING: u8 = 64;

pub const NODE_MOTION: u8 = 6;
pub const NODE_CONTROLS: u8 = 7;
pub const EVENT_MELEE: u8 = 5;

pub const K_DRIVES_OFF_MPS: f32 = 2.0;
pub const K_PARKED_MOVES_MPS: f32 = 1.0;
pub const K_MELEE_LEASH_M: f32 = 1.5;
pub const K_MELEE_BACK_M: f32 = 0.6;
pub const K_MELEE_AI_AFTER_MS: u64 = 1500;
pub const K_MELEE_MOVE_WAIT_MS: u64 = 900;
pub const K_MELEE_MOVE_ASK_MS: u64 = 120;
pub const K_MELEE_MOVE_ASKS: i32 = 5;
pub const K_MELEE_MOVE_HOLD_MS: u64 = 900;
pub const K_REACTION_KEEP_MS: u64 = 2600;
pub const K_FROZEN_MISSES: i32 = 2;
pub const K_FROZEN_REMAKE_MS: u64 = 10000;
pub const K_MELEE_SAFE_HEALTH: i32 = 60;
pub const K_MELEE_PROOF: i32 = 16;
pub const K_MELEE_PROOF_MS: u64 = 3000;
pub const K_GRAB_MAX_MS: u64 = 3000;
pub const K_GRAB_HOLD_MS: u64 = 5000;
pub const K_BAIL_MPS: f32 = 4.0;
pub const K_BAIL_TOOK_MS: u64 = 200;
pub const K_DOWN_PLACE_M: f32 = 1.0;
pub const K_DOWN_THROW_MPS: f32 = 2.0;
pub const K_MELEE_SAY_AGAIN_MS: u64 = 4000;
pub const K_MELEE_CLIPS_WAIT_MS: u64 = 50;

pub fn motion_name(m: u8) -> &'static str {
    const NAMES: [&str; K_MOTION_COUNT] = [
        "idle",
        "walk",
        "run",
        "sprint",
        "jump",
        "fall",
        "swim",
        "climb",
        "ragdoll",
        "cover",
        "vehicle",
        "dead",
        "parachute",
    ];
    if (m as usize) < K_MOTION_COUNT {
        NAMES[m as usize]
    } else {
        "?"
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MotionIn {
    pub dead: bool,
    pub in_vehicle: bool,
    pub ragdoll: bool,
    pub climbing: bool,
    pub swimming: bool,
    pub cover: bool,
    pub jumping: bool,
    pub falling: bool,
    pub gait: i32,
}

pub fn motion_of(s: &MotionIn) -> u8 {
    if s.dead {
        return M_DEAD;
    }
    if s.in_vehicle {
        return M_VEHICLE;
    }
    if s.ragdoll {
        return M_RAGDOLL;
    }
    if s.climbing {
        return M_CLIMB;
    }
    if s.swimming {
        return M_SWIM;
    }
    if s.cover {
        return M_COVER;
    }
    if s.jumping {
        return M_JUMP;
    }
    if s.falling {
        return M_FALL;
    }
    s.gait.clamp(0, 3) as u8
}

pub fn forget_persistent_tasks(stance: &mut u8, chute: &mut u8, scenario: &mut u32) {
    if *stance == 4 || *stance == 5 || *stance == 10 {
        *stance = 0;
    }
    *chute = 0;
    *scenario = 0;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JumpDetector {
    pub vz: f32,
    pub vz_air: f32,
    pub hold_ms: u32,
    pub rearm_ms: u32,
    pub settle_ms: u32,
    pub last_seen: u64,
    pub last_start: u64,
    pub unsettled_at: u64,
    pub held: bool,
    pub by_native: i32,
    pub by_speed: i32,
    pub settled_out: i32,
}

impl Default for JumpDetector {
    fn default() -> Self {
        JumpDetector {
            vz: 2.5,
            vz_air: 0.0,
            hold_ms: 300,
            rearm_ms: 700,
            settle_ms: 1000,
            last_seen: 0,
            last_start: 0,
            unsettled_at: 0,
            held: false,
            by_native: 0,
            by_speed: 0,
            settled_out: 0,
        }
    }
}

impl JumpDetector {
    pub fn unsettle(&mut self, now: u64) {
        self.unsettled_at = now;
    }

    pub fn settled(&self, now: u64) -> bool {
        self.unsettled_at == 0 || now.wrapping_sub(self.unsettled_at) >= self.settle_ms as u64
    }

    pub fn needs_air_check(&self, vertical_speed: f32) -> bool {
        self.vz_air > 0.0
            && vertical_speed > self.vz_air
            && (self.vz <= 0.0 || vertical_speed <= self.vz)
    }

    pub fn step(
        &mut self,
        now: u64,
        native_jumping: bool,
        vertical_speed: f32,
        on_foot: bool,
        climbing: bool,
        in_air: bool,
        ragdoll: bool,
        swimming: bool,
    ) -> bool {
        if !on_foot {
            self.unsettle(now);
        }
        let infer_from_rise = on_foot && !climbing && !swimming;
        let mut fast = self.vz > 0.0 && infer_from_rise && vertical_speed > self.vz;
        if !fast
            && self.vz_air > 0.0
            && infer_from_rise
            && in_air
            && !ragdoll
            && vertical_speed > self.vz_air
        {
            fast = true;
        }
        if fast && !self.settled(now) {
            fast = false;
            if !self.held && !(native_jumping && on_foot) {
                self.settled_out += 1;
            }
        }
        let any = (native_jumping && on_foot) || fast;
        let mut start = false;
        if any {
            if !self.held
                && (self.last_start == 0
                    || now.wrapping_sub(self.last_start) >= self.rearm_ms as u64)
            {
                start = true;
                self.last_start = now;
                if native_jumping {
                    self.by_native += 1;
                } else {
                    self.by_speed += 1;
                }
            }
            self.last_seen = now;
            self.held = true;
        } else if self.held && now.wrapping_sub(self.last_seen) >= self.hold_ms as u64 {
            self.held = false;
        }
        start
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    None,
    Boarding,
    Leaving,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoardState {
    pub phase: Phase,
    pub since: u64,
    pub veh: u16,
    pub seat: i8,
    pub out_at: u64,
    pub refused: u16,
    pub leave_gave_up: bool,
    pub bail_at: u64,
}

impl Default for Phase {
    fn default() -> Self {
        Phase::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoardIn {
    pub enabled: bool,
    pub seated_net: u16,
    pub seated_seat: i8,
    pub entering: bool,
    pub enter_net: u16,
    pub enter_seat: i8,
    pub veh_exists: bool,
    pub dist: f32,
    pub drives_off: bool,
    pub in_target: bool,
    pub in_any: bool,
    pub leaving: bool,
    pub fast: bool,
    pub drawn_seated: bool,
}

impl Default for BoardIn {
    fn default() -> Self {
        BoardIn {
            enabled: true,
            seated_net: 0,
            seated_seat: 0,
            entering: false,
            enter_net: 0,
            enter_seat: 0,
            veh_exists: false,
            dist: 1e9,
            drives_off: false,
            in_target: false,
            in_any: false,
            leaving: false,
            fast: false,
            drawn_seated: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    None,
    Enter,
    Seat,
    Cancel,
    Leave,
    Bail,
    LeaveFail,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardOut {
    pub act: Act,
    pub veh: u16,
    pub seat: i8,
    pub hold: bool,
    pub why: &'static str,
}

impl Default for BoardOut {
    fn default() -> Self {
        BoardOut {
            act: Act::None,
            veh: 0,
            seat: 0,
            hold: false,
            why: "",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoardParams {
    pub near_m: f32,
    pub far_m: f32,
    pub enter_ms: u32,
    pub leave_ms: u32,
    pub settle_ms: u32,
}

impl Default for BoardParams {
    fn default() -> Self {
        BoardParams {
            near_m: 10.0,
            far_m: 15.0,
            enter_ms: 6000,
            leave_ms: 4000,
            settle_ms: 600,
        }
    }
}

pub fn parked_car_driven(has_driver: bool, speed_mps: f32) -> bool {
    has_driver || speed_mps >= K_PARKED_MOVES_MPS
}

pub fn melee_leashed(leashed: bool, off_pose_m: f32) -> bool {
    if leashed {
        off_pose_m > K_MELEE_BACK_M
    } else {
        off_pose_m > K_MELEE_LEASH_M
    }
}

pub fn melee_ai_fights(moves_heard: bool, since_fight_ms: u64) -> bool {
    !moves_heard && since_fight_ms >= K_MELEE_AI_AFTER_MS
}

pub fn move_over(playing: u32, current: u32, since_ms: u64) -> bool {
    current != playing || since_ms >= K_MELEE_MOVE_HOLD_MS
}

pub fn own_move(
    current: u32,
    reaction: bool,
    wanted: u32,
    playing: u32,
    ai_fights: bool,
) -> bool {
    current != 0
        && !reaction
        && current != wanted
        && current != playing
        && !ai_fights
}

pub fn reaction_cut(since_ms: u64, off_pose_m: f32) -> bool {
    since_ms >= K_REACTION_KEEP_MS && off_pose_m > K_MELEE_LEASH_M
}

pub fn frozen_copy(struck: bool, misses: i32, since_remake_ms: u64) -> bool {
    struck && misses >= K_FROZEN_MISSES && since_remake_ms >= K_FROZEN_REMAKE_MS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveDo {
    Wait,
    Tell,
    CutAndTell,
    Plays,
    TooLate,
}

pub fn move_step(
    plays: bool,
    current: u32,
    asks: i32,
    since_ms: u64,
    since_ask_ms: u64,
    orders_ok: bool,
) -> MoveDo {
    if plays && asks != 0 {
        return MoveDo::Plays;
    }
    if since_ms > K_MELEE_MOVE_WAIT_MS || (asks >= K_MELEE_MOVE_ASKS && current != 0) {
        return MoveDo::TooLate;
    }
    if !orders_ok {
        return MoveDo::Wait;
    }
    if current != 0 || plays {
        return MoveDo::CutAndTell;
    }
    if asks == 0 {
        return MoveDo::Tell;
    }
    if since_ask_ms >= K_MELEE_MOVE_ASK_MS {
        MoveDo::CutAndTell
    } else {
        MoveDo::Wait
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BlowProof {
    pub known: bool,
    pub on: bool,
    pub had: bool,
}

impl BlowProof {
    pub fn due(&self, new_ped: bool, want: bool) -> bool {
        !self.known || want != self.on || (new_ped && self.on)
    }

    pub fn step(&mut self, new_ped: bool, want: bool, bit: bool) -> i32 {
        let left = bit && (!self.known || (new_ped && self.on && !self.had));
        let gone = self.on && !new_ped;
        let had_it = self.had;
        self.known = true;
        self.on = want;
        if want && gone {
            return -1;
        }
        if want {
            self.had = bit && !left;
            return if bit { -1 } else { 1 };
        }
        if gone {
            return if had_it || !bit { -1 } else { 0 };
        }
        if left {
            0
        } else {
            -1
        }
    }
}

pub fn melee_at_us_safe(proof: bool, health: i32) -> bool {
    proof || health > K_MELEE_SAFE_HEALTH
}

pub fn grab_stops(proof: bool, held_ms: u64) -> bool {
    !proof || held_ms >= K_GRAB_MAX_MS
}

pub fn car_fast(car_speed_mps: f32) -> bool {
    car_speed_mps > K_BAIL_MPS
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DownStart {
    pub place: bool,
    pub thrown: bool,
}

pub fn down_start(off_m: f32, speed_mps: f32) -> DownStart {
    DownStart {
        place: off_m > K_DOWN_PLACE_M,
        thrown: speed_mps > K_DOWN_THROW_MPS,
    }
}

pub fn board_step(k: &BoardParams, s: &mut BoardState, input: &BoardIn, now: u64) -> BoardOut {
    let mut o = BoardOut::default();
    if !input.entering && input.seated_net == 0 {
        s.refused = 0;
    }
    if !input.in_any {
        s.leave_gave_up = false;
        s.bail_at = 0;
    }
    if input.enabled
        && input.in_any
        && input.fast
        && !input.entering
        && s.phase != Phase::Boarding
        && !(s.bail_at != 0 && now.wrapping_sub(s.bail_at) >= K_BAIL_TOOK_MS)
    {
        if input.seated_net == 0 {
            if input.drawn_seated {
                o.hold = true;
                return o;
            }
            if s.bail_at != 0 {
                return o;
            }
            s.phase = Phase::None;
            s.bail_at = now;
            o.act = Act::Bail;
            o.why = "jumped out";
            return o;
        }
        if s.phase == Phase::None {
            return o;
        }
    }
    match s.phase {
        Phase::None => {
            if !input.enabled {
                return o;
            }
            if input.entering
                && input.enter_net != 0
                && !input.in_target
                && !input.in_any
                && input.veh_exists
                && input.dist < k.near_m
                && s.refused != input.enter_net
            {
                s.phase = Phase::Boarding;
                s.since = now;
                s.veh = input.enter_net;
                s.seat = input.enter_seat;
                o.act = Act::Enter;
                o.veh = s.veh;
                o.seat = s.seat;
                o.hold = true;
                o.why = "getting in near the car";
                return o;
            }
            if (!input.entering)
                && (input.seated_net == 0 || input.leaving)
                && input.in_any
                && !s.leave_gave_up
            {
                s.phase = Phase::Leaving;
                s.since = now;
                s.out_at = 0;
                o.act = Act::Leave;
                o.hold = true;
                o.why = if input.seated_net != 0 {
                    "getting out"
                } else {
                    "got out"
                };
                return o;
            }
            o
        }
        Phase::Boarding => {
            o.veh = s.veh;
            o.seat = s.seat;
            if input.in_target || (input.in_any && input.seated_net == s.veh) {
                s.phase = Phase::None;
                o.act = Act::Done;
                o.why = "sat down with the animation";
                return o;
            }
            let still_wants =
                (input.entering && input.enter_net == s.veh) || input.seated_net == s.veh;
            if !still_wants {
                s.phase = Phase::None;
                o.act = Act::Cancel;
                o.why = if input.seated_net != 0 {
                    "it sits in another vehicle"
                } else {
                    "it stopped getting in"
                };
                return o;
            }
            let give_up = if !input.veh_exists {
                Some("the vehicle is gone")
            } else if input.dist > k.far_m {
                Some("too far from the vehicle")
            } else if input.drives_off && input.seated_net == s.veh {
                Some("its car drives off")
            } else if now.wrapping_sub(s.since) >= k.enter_ms as u64 {
                Some("took too long")
            } else {
                None
            };
            if let Some(why) = give_up {
                s.phase = Phase::None;
                s.refused = s.veh;
                o.why = why;
                if input.seated_net == s.veh && input.veh_exists {
                    o.act = Act::Seat;
                    o.seat = input.seated_seat;
                } else {
                    o.act = Act::Cancel;
                }
                return o;
            }
            if input.entering && input.enter_net == s.veh && input.enter_seat != s.seat {
                s.seat = input.enter_seat;
                o.act = Act::Enter;
                o.seat = s.seat;
                o.why = "another seat";
            }
            o.hold = true;
            o
        }
        Phase::Leaving => {
            if (input.seated_net != 0 && !input.leaving) || input.entering {
                s.phase = Phase::None;
                o.act = Act::Done;
                o.why = "got back in";
                return o;
            }
            if !input.in_any {
                if s.out_at == 0 {
                    s.out_at = now;
                }
                if now.wrapping_sub(s.out_at) >= k.settle_ms as u64 && input.seated_net == 0 {
                    s.phase = Phase::None;
                    o.act = Act::Done;
                    o.why = "out with the animation";
                    return o;
                }
                o.hold = true;
                return o;
            }
            if now.wrapping_sub(s.since) >= k.leave_ms as u64 {
                s.phase = Phase::None;
                s.leave_gave_up = true;
                o.act = Act::LeaveFail;
                o.why = "still in after the time";
                return o;
            }
            o.hold = true;
            o
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeaveSignal {
    pub hold_ms: u32,
    pub since: u64,
    pub key_was: bool,
}

impl Default for LeaveSignal {
    fn default() -> Self {
        LeaveSignal {
            hold_ms: 5000,
            since: 0,
            key_was: false,
        }
    }
}

impl LeaveSignal {
    pub fn step(&mut self, now: u64, seated: bool, key_down: bool, key_for_game: bool) -> bool {
        let edge = key_down && !self.key_was;
        self.key_was = key_down;
        if !seated {
            self.since = 0;
            return false;
        }
        if edge && key_for_game && self.since == 0 {
            self.since = now;
        }
        if self.since != 0 && now.wrapping_sub(self.since) >= self.hold_ms as u64 {
            self.since = 0;
        }
        self.since != 0
    }
}

pub fn first_free_seat(occupied: &[bool], except: i32) -> i32 {
    for (i, &taken) in occupied.iter().enumerate() {
        let seat = i as i32 - 1;
        if seat != except && !taken {
            return seat;
        }
    }
    -2
}

#[derive(Debug, Clone, Copy, Default, Eq)]
pub struct MotionNode {
    pub motion: u8,
    pub bits: u8,
    pub enter_net: u16,
    pub enter_seat: i8,
    pub t: u32,
    pub has_t: bool,
}

impl PartialEq for MotionNode {
    fn eq(&self, other: &Self) -> bool {
        self.same_state(other)
    }
}

#[allow(clippy::derived_hash_with_manual_eq)]
impl MotionNode {
    pub fn same_state(&self, o: &MotionNode) -> bool {
        self.motion == o.motion
            && self.bits == o.bits
            && self.enter_net == o.enter_net
            && self.enter_seat == o.enter_seat
    }
}

pub fn motion_data(m: &MotionNode) -> Vec<u8> {
    let mut d = vec![
        m.motion,
        m.bits,
        (m.enter_net & 0xFF) as u8,
        (m.enter_net >> 8) as u8,
        m.enter_seat as u8,
    ];
    if m.has_t {
        for i in 0..4 {
            d.push((m.t >> (8 * i)) as u8);
        }
    }
    d
}

pub fn read_motion(d: &[u8], m: &mut MotionNode) -> bool {
    if d.len() < 2 {
        return false;
    }
    *m = MotionNode::default();
    m.motion = d[0];
    m.bits = d[1];
    if d.len() >= 5 {
        m.enter_net = u16::from_le_bytes([d[2], d[3]]);
        m.enter_seat = d[4] as i8;
    }
    if d.len() >= 9 {
        m.t = u32::from_le_bytes([d[5], d[6], d[7], d[8]]);
        m.has_t = true;
    }
    true
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TimedMotion {
    pub t: u32,
    pub came: u64,
    pub m: MotionNode,
}

pub fn motion_time(
    m: &MotionNode,
    have_newest: bool,
    newest_pose_t: u32,
    now_shared: u32,
) -> u32 {
    if m.has_t {
        m.t
    } else if have_newest {
        newest_pose_t
    } else {
        now_shared
    }
}

pub fn motion_due(
    queue: &mut VecDeque<TimedMotion>,
    drawn_at: u32,
    now: u64,
    shown: &mut MotionNode,
    max_wait_ms: u64,
) -> bool {
    let mut changed = false;
    while let Some(front) = queue.front() {
        let due = (drawn_at.wrapping_sub(front.t) as i32) >= 0
            || now.wrapping_sub(front.came) > max_wait_ms;
        if !due {
            break;
        }
        changed = changed || !front.m.same_state(shown);
        *shown = front.m;
        queue.pop_front();
    }
    changed
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Controls {
    pub steer: f32,
    pub throttle: f32,
    pub brake: f32,
    pub handbrake: f32,
}

pub fn unit8(v: f32) -> u8 {
    let c = if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    };
    (c * 255.0).round() as u8
}

pub fn controls_data(c: &Controls) -> Vec<u8> {
    let s = if c.steer < -1.0 {
        -1.0
    } else if c.steer > 1.0 {
        1.0
    } else {
        c.steer
    };
    vec![
        ((s * 127.0).round() as i32 as i8) as u8,
        unit8(c.throttle),
        unit8(c.brake),
        unit8(c.handbrake),
    ]
}

pub fn read_controls(d: &[u8], c: &mut Controls) -> bool {
    if d.len() < 4 {
        return false;
    }
    c.steer = (d[0] as i8) as f32 / 127.0;
    c.throttle = d[1] as f32 / 255.0;
    c.brake = d[2] as f32 / 255.0;
    c.handbrake = d[3] as f32 / 255.0;
    true
}

pub fn controls_changed(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return true;
    }
    if a.is_empty() {
        return false;
    }
    if ((a[0] as i8) as i32 - (b[0] as i8) as i32).abs() > 3 {
        return true;
    }
    for i in 1..a.len() {
        if (a[i] as i32 - b[i] as i32).abs() > 8 {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Melee {
    pub phase: u8,
    pub target: u16,
    pub weapon: u64,
    pub pos: [f32; 3],
    pub action: u32,
    pub clips: u32,
    pub moves_come: bool,
}

pub fn melee_data(m: &Melee) -> Vec<u8> {
    let mut d = vec![0u8; 31];
    d[0] = m.phase;
    d[1..3].copy_from_slice(&m.target.to_le_bytes());
    d[3..11].copy_from_slice(&m.weapon.to_le_bytes());
    for i in 0..3 {
        d[11 + 4 * i..15 + 4 * i].copy_from_slice(&m.pos[i].to_le_bytes());
    }
    d[23..27].copy_from_slice(&m.action.to_le_bytes());
    d[27..31].copy_from_slice(&m.clips.to_le_bytes());
    d
}

pub fn read_melee(d: &[u8], m: &mut Melee) -> bool {
    if d.len() < 3 {
        return false;
    }
    *m = Melee::default();
    m.phase = d[0];
    m.target = u16::from_le_bytes([d[1], d[2]]);
    if d.len() >= 11 {
        m.weapon = u64::from_le_bytes([
            d[3], d[4], d[5], d[6], d[7], d[8], d[9], d[10],
        ]);
    }
    if d.len() >= 23 {
        for i in 0..3 {
            m.pos[i] = f32::from_le_bytes([
                d[11 + 4 * i],
                d[12 + 4 * i],
                d[13 + 4 * i],
                d[14 + 4 * i],
            ]);
        }
    }
    if d.len() >= 27 {
        m.action = u32::from_le_bytes([d[23], d[24], d[25], d[26]]);
    }
    m.moves_come = d.len() >= 31;
    if m.moves_come {
        m.clips = u32::from_le_bytes([d[27], d[28], d[29], d[30]]);
    }
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    Nothing,
    Starts,
    Changes,
    Again,
    Ends,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OurFight {
    pub on: bool,
    pub target: u16,
    pub said_at: u64,
    pub last_move: u32,
    pub next: u32,
    pub next_at: u64,
}

impl OurFight {
    pub fn starts(&mut self, move_now: u32, clips: u32, now: u64) -> bool {
        if move_now != self.next {
            self.next_at = now;
        }
        self.next = move_now;
        if move_now == 0 {
            self.last_move = 0;
        }
        move_now != 0
            && move_now != self.last_move
            && (clips != 0 || now.wrapping_sub(self.next_at) >= K_MELEE_CLIPS_WAIT_MS)
    }

    pub fn look(
        &mut self,
        in_: bool,
        target_now: u16,
        move_now: u32,
        now: u64,
        action: &mut u32,
    ) -> Say {
        *action = if move_now != 0 && move_now != self.last_move {
            move_now
        } else {
            0
        };
        self.last_move = move_now;
        let mut say = Say::Nothing;
        if in_ != self.on {
            say = if in_ { Say::Starts } else { Say::Ends };
        } else if in_ && target_now != self.target {
            say = Say::Changes;
        } else if in_
            && (*action != 0 || now.wrapping_sub(self.said_at) >= K_MELEE_SAY_AGAIN_MS)
        {
            say = Say::Again;
        }
        if say == Say::Nothing {
            return say;
        }
        self.on = in_;
        self.target = target_now;
        self.said_at = now;
        say
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn motion_of_tests() {
        let mut s = MotionIn::default();
        assert_eq!(motion_of(&s), M_IDLE);
        s.gait = 2;
        assert_eq!(motion_of(&s), M_RUN);
        s.falling = true;
        assert_eq!(motion_of(&s), M_FALL);
        s.jumping = true;
        assert_eq!(motion_of(&s), M_JUMP);
        s.swimming = true;
        assert_eq!(motion_of(&s), M_SWIM);
        s.climbing = true;
        assert_eq!(motion_of(&s), M_CLIMB);
        s.ragdoll = true;
        assert_eq!(motion_of(&s), M_RAGDOLL);
        s.in_vehicle = true;
        assert_eq!(motion_of(&s), M_VEHICLE);
        s.dead = true;
        assert_eq!(motion_of(&s), M_DEAD);
        let mut w = MotionIn::default();
        w.gait = 9;
        assert_eq!(motion_of(&w), M_SPRINT);
        assert_eq!(motion_name(M_CLIMB), "climb");
        assert_eq!(motion_name(M_PARACHUTE), "parachute");
        let mut chute = MotionNode::default();
        chute.motion = M_PARACHUTE;
        chute.bits = MB_INJURED;
        let mut chute_back = MotionNode::default();
        assert!(read_motion(&motion_data(&chute), &mut chute_back));
        assert!(chute_back == chute && (chute_back.bits & MB_INJURED) != 0);
        let mut open = chute;
        open.bits = MB_INJURED | MB_CHUTE_OPEN;
        let mut open_back = MotionNode::default();
        assert!(read_motion(&motion_data(&open), &mut open_back));
        assert!(open_back == open && (open_back.bits & MB_CHUTE_OPEN) != 0);
        assert!(open_back.bits & MB_INJURED != 0);
        assert!(open != chute && (chute_back.bits & MB_CHUTE_OPEN) == 0);
        let mut dive = MotionNode::default();
        dive.motion = M_SWIM;
        dive.bits = MB_UNDER;
        let mut dive_back = MotionNode::default();
        assert!(read_motion(&motion_data(&dive), &mut dive_back));
        assert!(dive_back == dive && dive_back.bits & MB_UNDER != 0);
        assert!(dive_back.bits & (MB_LADDER | MB_DUCK) == 0);
        assert!(MB_UNDER != MB_LADDER && MB_UNDER != MB_CHUTE_OPEN);
        let mut surface = MotionNode::default();
        surface.motion = M_SWIM;
        let mut surface_back = MotionNode::default();
        assert!(read_motion(&motion_data(&surface), &mut surface_back));
        assert!(surface_back.bits & MB_UNDER == 0 && surface_back != dive);
    }

    fn persistent_task_tests() {
        for phase in [1u8, 2] {
            let mut stance = 4u8;
            let mut chute = phase;
            let mut scenario = 0u32;
            forget_persistent_tasks(&mut stance, &mut chute, &mut scenario);
            assert!(stance == 0 && chute == 0);
        }
        let mut stance = 5u8;
        let mut chute = 0u8;
        let mut scenario = 0x12345678u32;
        forget_persistent_tasks(&mut stance, &mut chute, &mut scenario);
        assert!(stance == 0 && scenario == 0);
        stance = 6;
        forget_persistent_tasks(&mut stance, &mut chute, &mut scenario);
        assert!(stance == 6 && chute == 0 && scenario == 0);
    }

    fn jump_tests() {
        let mut j = JumpDetector::default();
        assert!(!j.step(1000, false, 0.0, true, false, false, false, false) && !j.held);
        assert!(j.step(1050, false, 3.2, true, false, false, false, false));
        assert!(j.held);
        assert!(!j.step(1100, false, 3.0, true, false, false, false, false));
        assert!(!j.step(1300, false, -1.0, true, false, false, false, false) && j.held);
        assert!(!j.step(1401, false, -1.0, true, false, false, false, false) && !j.held);
        assert!(!j.step(1500, false, 3.0, true, false, false, false, false));
        assert!(!j.step(1900, false, 0.0, true, false, false, false, false) && !j.held);
        assert!(j.step(2000, true, 0.0, true, false, false, false, false));
        assert!(j.by_speed == 1 && j.by_native == 1);
        let mut k = JumpDetector::default();
        assert!(!k.step(1000, false, 8.0, false, false, false, false, false));
        assert!(!k.step(1100, false, 8.0, true, true, false, false, false));
        let mut n = JumpDetector::default();
        n.vz = 0.0;
        assert!(!n.step(1000, false, 9.0, true, false, false, false, false));
        assert!(n.step(1100, true, 0.0, true, false, false, false, false));
        let mut a = JumpDetector::default();
        a.vz_air = 1.2;
        assert!(a.needs_air_check(1.8) && !a.needs_air_check(1.0) && !a.needs_air_check(3.0));
        assert!(!a.step(1000, false, 1.8, true, false, false, false, false));
        assert!(!a.step(1100, false, 1.8, true, false, true, true, false));
        assert!(!a.step(1200, false, 1.0, true, false, true, false, false));
        assert!(a.step(1300, false, 1.8, true, false, true, false, false) && a.by_speed == 1);
        let mut swimmer = JumpDetector::default();
        swimmer.vz_air = 1.2;
        assert!(!swimmer.step(1000, false, 3.2, true, false, false, false, true));
        assert!(!swimmer.step(1050, false, 1.8, true, false, true, false, true));
        assert!(!swimmer.held && swimmer.by_speed == 0);
        assert!(swimmer.step(1100, false, 3.2, true, false, false, false, false));
        let mut water_edge = JumpDetector::default();
        assert!(water_edge.step(1000, true, 3.2, true, false, false, false, true));
        assert!(water_edge.by_native == 1 && water_edge.by_speed == 0 && water_edge.held);
        assert!(
            !water_edge.step(1200, false, 3.2, true, false, false, false, true) && water_edge.held
        );
        assert!(
            !water_edge.step(1300, false, 3.2, true, false, false, false, true) && !water_edge.held
        );
        let mut off = JumpDetector::default();
        assert!(!off.step(1000, false, 1.8, true, false, true, false, false));
        let mut car = JumpDetector::default();
        assert!(!car.step(1000, false, 0.0, false, false, false, false, false));
        assert!(!car.step(1030, false, 10.8, true, false, false, false, false));
        assert!(!car.held && car.settled_out == 1 && car.by_speed == 0);
        assert!(car.step(1500, true, 0.0, true, false, false, false, false));
        assert!(!car.step(1900, false, 0.0, true, false, false, false, false) && !car.held);
        assert!(car.step(2300, false, 3.2, true, false, false, false, false) && car.by_speed == 1);
        let mut rag = JumpDetector::default();
        rag.unsettle(5000);
        assert!(!rag.step(5000, false, 0.0, true, false, false, false, false));
        rag.unsettle(5400);
        assert!(!rag.step(5900, false, 15.5, true, false, false, false, false) && rag.settled_out == 1);
        assert!(rag.step(6400, false, 3.2, true, false, false, false, false));
        let fresh = JumpDetector::default();
        assert!(fresh.settled(0));
        let mut fresh = fresh;
        assert!(fresh.step(10, false, 3.2, true, false, false, false, false));
    }

    fn entering(net: u16, seat: i8, dist: f32) -> BoardIn {
        BoardIn {
            entering: true,
            enter_net: net,
            enter_seat: seat,
            veh_exists: true,
            dist,
            ..Default::default()
        }
    }

    fn board_tests() {
        let k = BoardParams::default();
        {
            let mut s = BoardState::default();
            let mut input = entering(7, -1, 4.0);
            let mut o = board_step(&k, &mut s, &input, 1000);
            assert!(o.act == Act::Enter && o.veh == 7 && o.seat == -1 && o.hold && s.phase == Phase::Boarding);
            o = board_step(&k, &mut s, &input, 2000);
            assert!(o.act == Act::None && o.hold);
            input.entering = false;
            input.seated_net = 7;
            input.seated_seat = -1;
            o = board_step(&k, &mut s, &input, 3000);
            assert!(o.act == Act::None && o.hold);
            input.in_target = true;
            input.in_any = true;
            o = board_step(&k, &mut s, &input, 3500);
            assert!(o.act == Act::Done && !o.hold && s.phase == Phase::None);
        }
        {
            let mut s = BoardState::default();
            assert_eq!(board_step(&k, &mut s, &entering(7, 0, 25.0), 1000).act, Act::None);
            assert_eq!(s.phase, Phase::None);
        }
        {
            let mut s = BoardState::default();
            let mut input = entering(7, 0, 4.0);
            board_step(&k, &mut s, &input, 1000);
            input.entering = false;
            input.seated_net = 7;
            input.seated_seat = 0;
            let mut o = board_step(&k, &mut s, &input, 7001);
            assert!(o.act == Act::Seat && o.seat == 0 && s.phase == Phase::None);
            o = board_step(&k, &mut s, &entering(7, 0, 4.0), 7100);
            assert_eq!(o.act, Act::None);
            let mut t = BoardState::default();
            let e = entering(8, 1, 4.0);
            board_step(&k, &mut t, &e, 1000);
            o = board_step(&k, &mut t, &e, 7001);
            assert!(o.act == Act::Cancel && t.phase == Phase::None);
        }
        {
            let mut s = BoardState::default();
            let mut input = entering(7, 0, 4.0);
            board_step(&k, &mut s, &input, 1000);
            input.drives_off = true;
            assert!(board_step(&k, &mut s, &input, 1500).act == Act::None && s.phase == Phase::Boarding);
            input.entering = false;
            input.seated_net = 7;
            input.seated_seat = 0;
            input.drives_off = false;
            assert_eq!(board_step(&k, &mut s, &input, 2000).act, Act::None);
            input.drives_off = true;
            let o = board_step(&k, &mut s, &input, 2500);
            assert!(o.act == Act::Seat && o.seat == 0 && s.phase == Phase::None);
        }
        {
            let mut s = BoardState::default();
            let mut input = entering(7, -1, 4.0);
            board_step(&k, &mut s, &input, 1000);
            input.dist = 16.0;
            assert_eq!(board_step(&k, &mut s, &input, 1500).act, Act::Cancel);
            let mut t = BoardState::default();
            let mut e = entering(7, -1, 4.0);
            board_step(&k, &mut t, &e, 1000);
            e.veh_exists = false;
            assert_eq!(board_step(&k, &mut t, &e, 1200).act, Act::Cancel);
        }
        {
            let mut s = BoardState::default();
            let input = entering(7, -1, 4.0);
            board_step(&k, &mut s, &input, 1000);
            let none = BoardIn {
                veh_exists: true,
                dist: 4.0,
                ..Default::default()
            };
            let o = board_step(&k, &mut s, &none, 1500);
            assert!(o.act == Act::Cancel && !o.hold);
        }
        {
            let mut s = BoardState::default();
            board_step(&k, &mut s, &entering(7, -1, 4.0), 1000);
            let o = board_step(&k, &mut s, &entering(7, 0, 4.0), 1200);
            assert!(o.act == Act::Enter && o.seat == 0 && o.hold);
        }
        {
            let mut s = BoardState::default();
            let mut input = BoardIn {
                in_any: true,
                ..Default::default()
            };
            let mut o = board_step(&k, &mut s, &input, 1000);
            assert!(o.act == Act::Leave && o.hold && s.phase == Phase::Leaving);
            assert!(board_step(&k, &mut s, &input, 2000).hold);
            input.in_any = false;
            assert!(board_step(&k, &mut s, &input, 2500).hold);
            o = board_step(&k, &mut s, &input, 3100);
            assert!(o.act == Act::Done && !o.hold);
            let mut t = BoardState::default();
            let mut stuck = BoardIn {
                in_any: true,
                ..Default::default()
            };
            board_step(&k, &mut t, &stuck, 1000);
            assert_eq!(board_step(&k, &mut t, &stuck, 5001).act, Act::LeaveFail);
            assert!(board_step(&k, &mut t, &stuck, 5100).act == Act::None && t.phase == Phase::None);
            stuck.in_any = false;
            board_step(&k, &mut t, &stuck, 6000);
            assert!(!t.leave_gave_up);
        }
        {
            let mut s = BoardState::default();
            let mut input = BoardIn {
                in_any: true,
                seated_net: 9,
                ..Default::default()
            };
            assert!(board_step(&k, &mut s, &input, 1000).act == Act::None && s.phase == Phase::None);
            input.leaving = true;
            let o = board_step(&k, &mut s, &input, 1100);
            assert!(o.act == Act::Leave && o.hold && s.phase == Phase::Leaving && o.why == "getting out");
            input.in_any = false;
            assert!(board_step(&k, &mut s, &input, 1800).hold);
            assert!(board_step(&k, &mut s, &input, 2600).hold && s.phase == Phase::Leaving);
            input.seated_net = 0;
            input.leaving = false;
            assert_eq!(board_step(&k, &mut s, &input, 2700).act, Act::Done);
        }
        {
            let mut s = BoardState::default();
            let mut input = BoardIn {
                in_any: true,
                seated_net: 9,
                leaving: true,
                ..Default::default()
            };
            assert_eq!(board_step(&k, &mut s, &input, 1000).act, Act::Leave);
            input.in_any = false;
            input.leaving = false;
            let o = board_step(&k, &mut s, &input, 1500);
            assert!(o.act == Act::Done && s.phase == Phase::None && o.why == "got back in");
        }
        {
            let mut s = BoardState::default();
            let mut input = entering(7, -1, 4.0);
            input.enabled = false;
            assert_eq!(board_step(&k, &mut s, &input, 1000).act, Act::None);
            let out = BoardIn {
                in_any: true,
                enabled: false,
                ..Default::default()
            };
            assert_eq!(board_step(&k, &mut s, &out, 1000).act, Act::None);
        }
    }

    fn seat_wire_timeline_bail_tests() {
        assert_eq!(first_free_seat(&[false, false, false, false], -2), -1);
        assert_eq!(first_free_seat(&[true, false, true, false], -2), 0);
        assert_eq!(first_free_seat(&[true, true, true, false], -2), 2);
        assert_eq!(first_free_seat(&[true, true], -2), -2);
        assert_eq!(first_free_seat(&[false, false], -1), 0);
        assert_eq!(first_free_seat(&[], -2), -2);

        let mut m = MotionNode::default();
        m.motion = M_SPRINT;
        m.bits = MB_DUCK | MB_ENTERING;
        m.enter_net = 0x1234;
        m.enter_seat = -1;
        let mut d = motion_data(&m);
        assert_eq!(d.len(), 5);
        let mut r = MotionNode::default();
        assert!(read_motion(&d, &mut r) && r == m);
        assert!(!read_motion(&[1], &mut r));
        assert!(read_motion(&[4, 0], &mut r) && r.motion == M_JUMP && r.enter_net == 0);
        assert!(!r.has_t);
        let mut timed = m;
        timed.t = 0xDEADBEEF;
        timed.has_t = true;
        d = motion_data(&timed);
        assert_eq!(d.len(), 9);
        assert!(read_motion(&d, &mut r) && r == m && r.has_t && r.t == 0xDEADBEEF);
        assert!(timed == m);
        let old = &d[..5];
        assert!(read_motion(old, &mut r) && r == m && !r.has_t);

        let c = Controls {
            steer: -1.0,
            throttle: 0.5,
            brake: 1.0,
            handbrake: 0.0,
        };
        d = controls_data(&c);
        assert!(d.len() == 4 && d[0] as i8 == -127 && d[1] == 128 && d[2] == 255 && d[3] == 0);
        let mut rc = Controls::default();
        assert!(read_controls(&d, &mut rc) && (rc.steer + 1.0).abs() < 0.01 && (rc.throttle - 0.5).abs() < 0.01);
        assert_eq!(
            controls_data(&Controls {
                steer: 3.0,
                throttle: 2.0,
                brake: -1.0,
                handbrake: 0.0
            })[0],
            127
        );
        assert!(!controls_changed(
            &controls_data(&Controls { steer: 0.10, throttle: 0.5, brake: 0.0, handbrake: 0.0 }),
            &controls_data(&Controls { steer: 0.11, throttle: 0.51, brake: 0.0, handbrake: 0.0 })
        ));
        assert!(controls_changed(
            &controls_data(&Controls { steer: 0.10, throttle: 0.5, brake: 0.0, handbrake: 0.0 }),
            &controls_data(&Controls { steer: 0.30, throttle: 0.5, brake: 0.0, handbrake: 0.0 })
        ));
        assert!(controls_changed(
            &controls_data(&Controls { steer: 0.0, throttle: 0.5, brake: 0.0, handbrake: 0.0 }),
            &controls_data(&Controls { steer: 0.0, throttle: 0.5, brake: 0.0, handbrake: 1.0 })
        ));

        let mut me = Melee {
            phase: 1,
            target: 3,
            weapon: 0xA2719263,
            ..Default::default()
        };
        me.pos[0] = 1.5;
        me.pos[2] = -2.0;
        d = melee_data(&me);
        assert_eq!(d.len(), 31);
        let mut rm = Melee::default();
        assert!(read_melee(&d, &mut rm) && rm.phase == 1 && rm.target == 3 && rm.weapon == me.weapon && rm.pos[0] == 1.5 && rm.pos[2] == -2.0);
        assert_eq!(rm.action, 0);
        me.action = 0x6762E804;
        d = melee_data(&me);
        assert_eq!(d.len(), 31);
        assert!(read_melee(&d, &mut rm) && rm.action == 0x6762E804 && rm.weapon == me.weapon && rm.pos[2] == -2.0);
        d.truncate(23);
        assert!(read_melee(&d, &mut rm) && rm.action == 0 && rm.target == 3);
        assert!(read_melee(&[0, 0, 0], &mut rm) && rm.phase == 0 && rm.target == 0);
        assert!(!read_melee(&[1], &mut rm));

        let mut q: VecDeque<TimedMotion> = VecDeque::new();
        let mut a = MotionNode::default();
        let mut b = MotionNode::default();
        let mut shown = MotionNode::default();
        a.motion = M_RAGDOLL;
        b.motion = M_IDLE;
        b.bits = MB_DUCK;
        q.push_back(TimedMotion { t: 1000, came: 50, m: a });
        q.push_back(TimedMotion { t: 1200, came: 60, m: b });
        assert!(!motion_due(&mut q, 900, 100, &mut shown, 1500) && q.len() == 2);
        assert!(motion_due(&mut q, 1000, 120, &mut shown, 1500) && shown == a && q.len() == 1);
        assert!(!motion_due(&mut q, 1100, 140, &mut shown, 1500) && shown == a);
        assert!(motion_due(&mut q, 1300, 160, &mut shown, 1500) && shown == b && q.is_empty());
        q.push_back(TimedMotion { t: 4294967290, came: 200, m: a });
        assert!(motion_due(&mut q, 10, 210, &mut shown, 1500) && shown == a);
        q.push_back(TimedMotion { t: 50000, came: 300, m: b });
        assert!(!motion_due(&mut q, 1000, 1700, &mut shown, 1500));
        assert!(motion_due(&mut q, 1000, 1801, &mut shown, 1500) && shown == b);
        assert_eq!(motion_time(&a, true, 777, 999), 777);
        assert_eq!(motion_time(&a, false, 0, 999), 999);
        let mut t = a;
        t.t = 555;
        t.has_t = true;
        assert_eq!(motion_time(&t, true, 777, 999), 555);

        assert!(!car_fast(0.0) && !car_fast(4.0) && car_fast(4.1));
        let k = BoardParams::default();
        let mut s = BoardState::default();
        let mut input = BoardIn {
            in_any: true,
            fast: true,
            veh_exists: true,
            seated_net: 7,
            ..Default::default()
        };
        assert_eq!(board_step(&k, &mut s, &input, 1000).act, Act::None);
        input.leaving = true;
        assert!(board_step(&k, &mut s, &input, 1100).act == Act::None && s.phase == Phase::None);
        input.leaving = false;
        input.seated_net = 0;
        input.drawn_seated = true;
        assert!(board_step(&k, &mut s, &input, 1300).act == Act::None && board_step(&k, &mut s, &input, 1300).hold);
        input.drawn_seated = false;
        let o = board_step(&k, &mut s, &input, 1400);
        assert!(o.act == Act::Bail && !o.hold && s.phase == Phase::None);
        assert_eq!(board_step(&k, &mut s, &input, 1420).act, Act::None);
        assert_eq!(board_step(&k, &mut s, &input, 1600).act, Act::Leave);
        input.in_any = false;
        input.fast = false;
        let mut t = BoardState::default();
        t.bail_at = 1400;
        assert!(board_step(&k, &mut t, &input, 1420).act == Act::None && t.bail_at == 0);
        let mut u = BoardState::default();
        input.in_any = true;
        assert!(board_step(&k, &mut u, &input, 2000).act == Act::Leave && u.phase == Phase::Leaving);
        input.fast = true;
        assert!(board_step(&k, &mut u, &input, 2300).act == Act::Bail && u.phase == Phase::None);
    }

    fn remaining_rule_tests() {
        let jab = 0x6762E804u32;
        let hook = 0x3CFEF157u32;
        let mut l = LeaveSignal::default();
        assert!(!l.step(1000, true, false, true));
        assert!(l.step(1100, true, true, true));
        assert!(l.step(1500, true, false, true));
        assert!(!l.step(2200, false, false, true));
        let mut held = LeaveSignal::default();
        assert!(!held.step(1000, false, true, true));
        assert!(!held.step(1100, true, true, true));
        let mut chat = LeaveSignal::default();
        assert!(!chat.step(1000, true, false, false));
        assert!(!chat.step(1100, true, true, false));
        assert!(!chat.step(1200, true, true, true));
        let mut stay = LeaveSignal::default();
        assert!(stay.step(1000, true, true, true));
        assert!(stay.step(5999, true, false, true));
        assert!(!stay.step(6000, true, false, true));
        assert!(stay.step(6100, true, true, true));
        let mut blocked = LeaveSignal::default();
        assert!(blocked.step(1000, true, true, true));
        assert!(blocked.step(4499, true, false, true));
        assert!(!blocked.step(4500, false, false, true));

        let d = down_start(0.3, 0.5);
        assert!(!d.place && !d.thrown);
        let d = down_start(1.5, 0.5);
        assert!(d.place && !d.thrown);
        let d = down_start(0.2, 9.0);
        assert!(!d.place && d.thrown);
        let d = down_start(K_DOWN_PLACE_M, K_DOWN_THROW_MPS);
        assert!(!d.place && !d.thrown);

        assert!(!parked_car_driven(false, 0.0));
        assert!(!parked_car_driven(false, 0.9));
        assert!(parked_car_driven(false, 1.0));
        assert!(parked_car_driven(true, 0.0));

        assert!(!melee_leashed(false, 1.0));
        assert!(!melee_leashed(false, K_MELEE_LEASH_M));
        assert!(melee_leashed(false, 1.6));
        assert!(melee_leashed(true, 1.0));
        assert!(!melee_leashed(true, 0.5));
        assert!(!melee_ai_fights(true, 60000));
        assert!(!melee_ai_fights(false, K_MELEE_AI_AFTER_MS - 1));
        assert!(melee_ai_fights(false, K_MELEE_AI_AFTER_MS));
        assert!(melee_at_us_safe(false, K_MELEE_SAFE_HEALTH + 1));
        assert!(!melee_at_us_safe(false, K_MELEE_SAFE_HEALTH));
        assert!(!melee_at_us_safe(false, 0));
        assert!(melee_at_us_safe(true, 1));
        assert!(grab_stops(false, 0) && !grab_stops(true, 0) && !grab_stops(true, 600) && grab_stops(true, K_GRAB_MAX_MS));

        let mut f = OurFight::default();
        let mut action = 0u32;
        assert!(f.starts(11, 0, 1000) == false);
        assert!(f.starts(11, 0, 1049) == false);
        assert!(f.starts(11, 0, 1050) == true);
        assert_eq!(f.look(true, 7, 11, 1050, &mut action), Say::Starts);
        assert_eq!(action, 11);
        assert_eq!(f.look(true, 7, 11, 1100, &mut action), Say::Nothing);
        assert_eq!(action, 0);
        assert_eq!(f.look(true, 8, 11, 1200, &mut action), Say::Changes);
        assert_eq!(f.look(false, 8, 0, 1300, &mut action), Say::Ends);
        assert!(f.starts(0, 0, 1300) == false);
        let mut bp = BlowProof::default();
        assert!(bp.due(true, false) && bp.step(true, false, false) == -1);
        assert!(!bp.due(false, false) && bp.due(false, true) && bp.step(false, true, false) == 1);
        assert!(bp.on && !bp.due(false, true) && bp.step(false, false, true) == 0 && !bp.on);
        assert!(bp.step(false, true, true) == -1 && bp.on && bp.step(false, false, true) == -1);
        let mut rp = BlowProof::default();
        assert!(rp.step(true, false, true) == 0 && !rp.on);
        let mut fp = BlowProof::default();
        assert!(fp.step(true, true, true) == -1 && fp.on && fp.step(false, false, true) == 0);
        let mut dp = BlowProof::default();
        let _ = (dp.step(true, false, false), dp.step(false, true, false));
        let mut ep = dp;
        assert!(dp.due(true, false) && dp.step(true, false, true) == 0 && !dp.on);
        assert!(ep.due(true, true) && ep.step(true, true, true) == -1 && ep.on && ep.step(false, false, true) == 0);
        let mut sp = BlowProof::default();
        let _ = sp.step(true, false, false);
        assert!(!sp.due(true, false));
        assert!(move_step(false, 0, 0, 0, 1_000_000, true) == MoveDo::Tell);
        assert!(move_step(false, hook, 0, 0, 1_000_000, true) == MoveDo::CutAndTell);
        assert!(move_step(true, jab, 0, 0, 1_000_000, true) == MoveDo::CutAndTell);
        assert!(move_step(true, 0, 0, 0, 1_000_000, true) == MoveDo::CutAndTell);
        assert!(move_step(false, hook, 1, 50, 50, true) == MoveDo::CutAndTell);
        assert!(move_step(false, 0, 1, 50, 50, true) == MoveDo::Wait);
        assert!(move_step(false, 0, 1, 250, K_MELEE_MOVE_ASK_MS, true) == MoveDo::CutAndTell);
        assert!(move_step(true, jab, 1, 50, 50, true) == MoveDo::Plays);
        assert!(move_step(false, 0, 3, K_MELEE_MOVE_WAIT_MS + 1, 50, true) == MoveDo::TooLate);
        assert!(move_step(false, hook, 0, 10, 1_000_000, false) == MoveDo::Wait);
        assert!(move_step(false, hook, K_MELEE_MOVE_ASKS - 1, 200, 35, true) == MoveDo::CutAndTell);
        assert!(move_step(false, hook, K_MELEE_MOVE_ASKS, 200, 35, true) == MoveDo::TooLate);
        assert!(move_step(true, jab, K_MELEE_MOVE_ASKS, 200, 35, true) == MoveDo::Plays);
        assert!(!move_over(jab, jab, 100));
        assert!(move_over(jab, hook, 100) && move_over(jab, 0, 100));
        assert!(move_over(jab, jab, K_MELEE_MOVE_HOLD_MS));
        assert!(own_move(hook, false, 0, jab, false) && own_move(hook, false, jab, 0, false) && own_move(hook, false, 0, 0, false));
        assert!(!own_move(hook, true, 0, jab, false));
        assert!(!own_move(jab, false, 0, jab, false) && !own_move(jab, false, jab, 0, false) && !own_move(0, false, 0, jab, false));
        assert!(!own_move(hook, false, 0, 0, true));
        assert!(reaction_cut(K_REACTION_KEEP_MS, 1.6));
        assert!(!reaction_cut(K_REACTION_KEEP_MS, 1.5));
        assert!(frozen_copy(true, 2, K_FROZEN_REMAKE_MS));
        assert!(!frozen_copy(false, 2, K_FROZEN_REMAKE_MS));
        assert!(!frozen_copy(true, 1, K_FROZEN_REMAKE_MS));
    }

    #[test]
    fn anim_models_all_rules() {
        motion_of_tests();
        persistent_task_tests();
        jump_tests();
        board_tests();
        seat_wire_timeline_bail_tests();
        remaining_rule_tests();
    }
}
