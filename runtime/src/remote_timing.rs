use crate::anim;
use crate::blend;
use crate::gait;
use crate::interp;
use crate::jitter;
use crate::wire;
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Copy, Debug)]
pub struct TimingConfig {
    pub mirror_delay_ms: i32,
    pub adaptive_delay: bool,
    pub delay_ms: i32,
    pub ahead_cap: bool,
    pub motion_timeline: bool,
    pub car_predict_ms: i32,
    pub ped_run_on_ms: i32,
    pub straight_turn_deg: f32,
    pub run_horizon: bool,
}

impl Default for TimingConfig {
    fn default() -> Self {
        TimingConfig {
            mirror_delay_ms: 1500,
            adaptive_delay: true,
            delay_ms: 70,
            ahead_cap: true,
            motion_timeline: true,
            car_predict_ms: 300,
            ped_run_on_ms: 150,
            straight_turn_deg: 8.0,
            run_horizon: true,
        }
    }
}

pub trait Host {
    fn shared_now(&mut self, now: u64) -> u32;
    fn entity_speed(&mut self, net: u16) -> f32;
}

#[derive(Clone, Debug)]
pub struct TimingRemote {
    pub net: u16,
    pub owner: u16,
    pub kind: u8,
    pub local_clock: bool,
    pub delay: jitter::Delay,
    pub interval: jitter::Interval,
    pub samples: VecDeque<(u32, wire::Pose)>,
    pub teleports: VecDeque<u32>,
    pub ps_target: [f32; 2],
    pub ps_dir: [f32; 2],
    pub ps_mbr: f32,
    pub ps_at: u64,
    pub ps_given: i32,
    pub ps_kept: i32,
    pub ps_dead: i32,
    pub ps_why: [i32; 7],
    pub motion: anim::MotionNode,
    pub have_motion: bool,
    pub motion_q: VecDeque<anim::TimedMotion>,
    pub motion_shown: anim::MotionNode,
    pub have_motion_shown: bool,
}

impl Default for TimingRemote {
    fn default() -> Self {
        TimingRemote {
            net: 0,
            owner: 0,
            kind: wire::ENTITY_PLAYER,
            local_clock: false,
            delay: jitter::Delay::default(),
            interval: jitter::Interval::default(),
            samples: VecDeque::new(),
            teleports: VecDeque::new(),
            ps_target: [0.0; 2],
            ps_dir: [0.0; 2],
            ps_mbr: -1.0,
            ps_at: 0,
            ps_given: 0,
            ps_kept: 0,
            ps_dead: 0,
            ps_why: [0; 7],
            motion: anim::MotionNode::default(),
            have_motion: false,
            motion_q: VecDeque::new(),
            motion_shown: anim::MotionNode::default(),
            have_motion_shown: false,
        }
    }
}

pub fn angle_lerp(a: f32, b: f32, t: f32) -> f32 {
    let d = interp::remainder(b - a, 6.2831853f32);
    a + d * t
}

pub fn render_time<H: Host>(
    host: &mut H,
    cfg: &TimingConfig,
    params: &jitter::Params,
    rm: &TimingRemote,
    now: u64,
) -> u32 {
    if rm.local_clock {
        return now.wrapping_sub(cfg.mirror_delay_ms as i64 as u64) as u32;
    }
    let d = if cfg.adaptive_delay && rm.delay.ms >= 0.0 {
        rm.delay.ms.round() as i32
    } else {
        cfg.delay_ms + rm.interval.extra_ms(params)
    };
    host.shared_now(now).wrapping_sub(d as u32)
}

pub fn sender_interval_ms(rm: &TimingRemote) -> i32 {
    let start = rm.samples.len().saturating_sub(24);
    let times: Vec<u32> = rm.samples.iter().skip(start).map(|s| s.0).collect();
    jitter::sender_interval(&times)
}

pub fn keep_straight<H: Host>(
    host: &mut H,
    cfg: &TimingConfig,
    rm: &mut TimingRemote,
    cur: [f32; 2],
    tx: f32,
    ty: f32,
    mbr: f32,
    starting: bool,
    now: u64,
) -> bool {
    let dx = tx - cur[0];
    let dy = ty - cur[1];
    let dl = (dx * dx + dy * dy).sqrt();
    if dl < 0.1 {
        return true;
    }
    let nx = dx / dl;
    let ny = dy / dl;
    let mut renew = rm.ps_at == 0 || now.wrapping_sub(rm.ps_at) > 3000;
    let mut why = if rm.ps_at == 0 { 0 } else { 1 };
    if !renew {
        let cos_a = nx * rm.ps_dir[0] + ny * rm.ps_dir[1];
        let ox = rm.ps_target[0] - cur[0];
        let oy = rm.ps_target[1] - cur[1];
        let along = ox * rm.ps_dir[0] + oy * rm.ps_dir[1];
        let lateral = (ox * rm.ps_dir[1] - oy * rm.ps_dir[0]).abs();
        let sp = host.entity_speed(rm.net);
        let turned = cos_a < (cfg.straight_turn_deg * 0.01745329252f32).cos();
        let near_end = along
            < gait::renew_when_left(gait::horizon(sp, cfg.run_horizon), cfg.run_horizon);
        renew = turned || near_end || lateral > 1.5;
        why = if turned {
            2
        } else if near_end {
            3
        } else {
            4
        };
    }
    if !renew && gait::order_too_slow(rm.ps_mbr, mbr) {
        renew = true;
        why = 6;
    }
    if !renew
        && mbr > 0.2
        && gait::order_dead(
            host.entity_speed(rm.net),
            now.wrapping_sub(rm.ps_at),
            starting,
        )
    {
        renew = true;
        rm.ps_dead += 1;
        why = 5;
    }
    if !renew {
        rm.ps_kept += 1;
        return true;
    }
    rm.ps_why[why as usize] += 1;
    rm.ps_target = [tx, ty];
    rm.ps_dir = [nx, ny];
    rm.ps_mbr = mbr;
    rm.ps_at = now;
    rm.ps_given += 1;
    false
}

pub fn ahead_room<H: Host>(
    host: &mut H,
    cfg: &TimingConfig,
    params: &jitter::Params,
    rm: &TimingRemote,
    now: u64,
    wanted: u32,
) -> u32 {
    if !cfg.ahead_cap || rm.samples.is_empty() {
        return wanted;
    }
    let rt = render_time(host, cfg, params, rm, now);
    let room = wire::tdiff(rm.samples.back().unwrap().0, rt);
    if room <= 0 {
        return 0;
    }
    wanted.min(room as u32)
}

pub fn delay_step(
    cfg: &TimingConfig,
    params: &jitter::Params,
    rm: &mut TimingRemote,
    lateness: &mut BTreeMap<u16, jitter::Lateness>,
    now: u64,
) {
    if rm.local_clock || !cfg.adaptive_delay {
        return;
    }
    let mut k = *params;
    k.interval_ms = sender_interval_ms(rm);
    let target = match lateness.get_mut(&rm.owner) {
        Some(f) => f.target(&k),
        None => k.min_ms,
    } as f32;
    rm.delay.step(target, now, &k);
}

pub fn motion_step<H: Host>(
    host: &mut H,
    cfg: &TimingConfig,
    params: &jitter::Params,
    rm: &mut TimingRemote,
    now: u64,
) {
    if !cfg.motion_timeline {
        rm.motion_q.clear();
        rm.motion_shown = rm.motion;
        rm.have_motion_shown = rm.have_motion;
        return;
    }
    let waiting = rm.motion_q.len();
    let drawn = render_time(host, cfg, params, rm, now);
    anim::motion_due(&mut rm.motion_q, drawn, now, &mut rm.motion_shown, 1500);
    if rm.motion_q.len() != waiting {
        rm.have_motion_shown = true;
    }
}

pub fn pose_at(cfg: &TimingConfig, rm: &TimingRemote, t: u32) -> Option<wire::Pose> {
    if rm.samples.is_empty() {
        return None;
    }
    let last = rm.samples.back().unwrap();
    if wire::tdiff(t, last.0) >= 0 {
        let ms = wire::tdiff(t, last.0);
        let mut out = last.1.clone();
        if rm.kind == wire::ENTITY_VEHICLE {
            let mut rate = if last.1.has_spin { last.1.spin[2] } else { 0.0 };
            if !rate.is_finite() || rate.abs() > interp::K_MAX_TURN_RATE {
                rate = 0.0;
            }
            let dt = ms as f32 / 1000.0;
            let h = cfg.car_predict_ms as f32 / 1000.0;
            let (pos, vel, _) = interp::carry_on(last.1.pos, last.1.vel, rate, dt, h);
            out.pos = pos;
            out.vel = vel;
            let mut turned = rate * dt.min(h);
            if turned.abs() > interp::K_MAX_TURN {
                turned = if turned > 0.0 {
                    interp::K_MAX_TURN
                } else {
                    -interp::K_MAX_TURN
                };
            }
            out.heading += turned;
            return Some(out);
        }
        let cap = cfg.ped_run_on_ms;
        if rm.kind == wire::ENTITY_PLAYER && ms > 0 {
            let (pos, vel) = interp::ped_carry(
                last.1.pos,
                last.1.vel,
                ms as f32 / 1000.0,
                cap as f32 / 1000.0,
            );
            out.pos = pos;
            out.vel = vel;
            if ms >= cap {
                out.flags &= !3u8;
            }
        } else {
            let dt = (if ms > cap { cap } else { ms }) as f32 / 1000.0;
            for k in 0..3 {
                out.pos[k] += last.1.vel[k] * dt;
            }
        }
        return Some(out);
    }
    if wire::tdiff(t, rm.samples.front().unwrap().0) <= 0 {
        return Some(rm.samples.front().unwrap().1.clone());
    }
    for i in (1..rm.samples.len()).rev() {
        let a = &rm.samples[i - 1];
        let b = &rm.samples[i];
        if wire::tdiff(t, a.0) >= 0 {
            for tp in &rm.teleports {
                if blend::in_span(a.0, b.0, *tp) {
                    return Some(if wire::tdiff(t, *tp) >= 0 {
                        b.1.clone()
                    } else {
                        a.1.clone()
                    });
                }
            }
            let span = wire::tdiff(b.0, a.0);
            let f = wire::tdiff(t, a.0) as f32 / (if span > 0 { span } else { 1 }) as f32;
            let mut out = b.1.clone();
            let span_s = span as f32 / 1000.0;
            match interp::hermite(
                a.1.pos, a.1.vel, b.1.pos, b.1.vel, span_s, f,
            ) {
                Some((pos, vel)) => {
                    out.pos = pos;
                    out.vel = vel;
                }
                None => {
                    for k in 0..3 {
                        out.pos[k] = a.1.pos[k] + (b.1.pos[k] - a.1.pos[k]) * f;
                        out.vel[k] = a.1.vel[k] + (b.1.vel[k] - a.1.vel[k]) * f;
                    }
                }
            }
            let spun = a.1.has_spin && b.1.has_spin;
            if spun {
                let (pa, pb) = (&a.1, &b.1);
                let (ang, spin) = interp::hermite_angle(
                    pa.rot[0], pa.spin[0], pb.rot[0], pb.spin[0], span_s, f,
                );
                out.rot[0] = ang;
                out.spin[0] = spin;
                let (ang, spin) = interp::hermite_angle(
                    pa.rot[1], pa.spin[1], pb.rot[1], pb.spin[1], span_s, f,
                );
                out.rot[1] = ang;
                out.spin[1] = spin;
                let (ang, spin) = interp::hermite_angle(
                    pa.heading, pa.spin[2], pb.heading, pb.spin[2], span_s, f,
                );
                out.heading = ang;
                out.spin[2] = spin;
            } else {
                out.heading = angle_lerp(a.1.heading, b.1.heading, f);
                out.rot[0] = angle_lerp(a.1.rot[0], b.1.rot[0], f);
                out.rot[1] = angle_lerp(a.1.rot[1], b.1.rot[1], f);
            }
            out.has_spin = spun;
            out.flags = if rm.kind == wire::ENTITY_PLAYER {
                interp::player_flags(a.1.flags, b.1.flags, f, t, b.0)
            } else if f < 0.5 {
                a.1.flags
            } else {
                b.1.flags
            };
            return Some(out);
        }
    }
    Some(rm.samples.front().unwrap().1.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        shared: u32,
        speed: f32,
        shared_calls: usize,
        speed_calls: usize,
    }

    impl Host for Mock {
        fn shared_now(&mut self, _now: u64) -> u32 {
            self.shared_calls += 1;
            self.shared
        }
        fn entity_speed(&mut self, _net: u16) -> f32 {
            self.speed_calls += 1;
            self.speed
        }
    }

    fn mock() -> Mock {
        Mock {
            shared: 0,
            speed: 0.0,
            shared_calls: 0,
            speed_calls: 0,
        }
    }

    fn pose(pos: [f32; 3], heading: f32, vel: [f32; 3]) -> wire::Pose {
        wire::Pose {
            pos,
            heading,
            vel,
            flags: 0,
            rot: [0.0; 2],
            has_spin: false,
            spin: [0.0; 3],
        }
    }

    fn cfg() -> TimingConfig {
        TimingConfig::default()
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn angle_lerp_takes_the_short_way() {
        assert!(close(angle_lerp(6.2, 0.1, 0.5), 6.2 + 0.1831853 * 0.5));
        assert!(close(angle_lerp(0.1, 6.2, 0.5), 0.1 - 0.1831853 * 0.5));
        assert!(close(angle_lerp(1.0, 2.0, 0.0), 1.0));
        assert!(close(angle_lerp(1.0, 2.0, 1.0), 2.0));
        assert!(close(angle_lerp(-0.02, 0.0, 1.0), 0.0));
    }

    #[test]
    fn render_time_local_clock_uses_mirror_delay_and_skips_shared() {
        let mut h = mock();
        let mut rm = TimingRemote::default();
        rm.local_clock = true;
        let c = cfg();
        let p = jitter::Params::default();
        assert_eq!(render_time(&mut h, &c, &p, &rm, 5000), 3500);
        assert_eq!(h.shared_calls, 0);
        rm.delay.ms = 900.0;
        assert_eq!(render_time(&mut h, &c, &p, &rm, 400), 400u32.wrapping_sub(1500));
    }

    #[test]
    fn render_time_adaptive_and_fallback_delays() {
        let mut h = mock();
        h.shared = 10_000;
        let mut rm = TimingRemote::default();
        let c = cfg();
        let p = jitter::Params::default();
        assert_eq!(render_time(&mut h, &c, &p, &rm, 50), 9930);
        assert_eq!(h.shared_calls, 1);
        rm.delay.ms = 123.6;
        assert_eq!(render_time(&mut h, &c, &p, &rm, 50), 9876);
        rm.delay.ms = 100.5;
        assert_eq!(render_time(&mut h, &c, &p, &rm, 50), 9899);

        let mut c2 = cfg();
        c2.adaptive_delay = false;
        rm.delay.ms = 500.0;
        for _ in 0..5 {
            rm.interval.add(150);
        }
        assert_eq!(render_time(&mut h, &c2, &p, &rm, 50), 9830);
        rm.interval = jitter::Interval::default();
        assert_eq!(render_time(&mut h, &c2, &p, &rm, 50), 9930);

        let mut c3 = cfg();
        c3.delay_ms = 200;
        c3.adaptive_delay = false;
        for _ in 0..5 {
            rm.interval.add(400);
        }
        assert_eq!(render_time(&mut h, &c3, &p, &rm, 50), 9600);
    }

    #[test]
    fn sender_interval_reads_only_last_24_samples() {
        let mut rm = TimingRemote::default();
        let p = wire::Pose::default();
        rm.samples.push_back((0, p.clone()));
        rm.samples.push_back((500, p.clone()));
        for i in 1..=24u32 {
            rm.samples.push_back((1000 + i * 33, p.clone()));
        }
        assert_eq!(sender_interval_ms(&rm), 33);
        let mut empty = TimingRemote::default();
        assert_eq!(sender_interval_ms(&empty), 50);
        empty.samples.push_back((10, p));
        assert_eq!(sender_interval_ms(&empty), 50);
    }

    #[test]
    fn keep_straight_short_target_keeps_without_side_effects() {
        let mut h = mock();
        let mut rm = TimingRemote::default();
        rm.ps_at = 1000;
        assert!(keep_straight(
            &mut h,
            &cfg(),
            &mut rm,
            [0.0, 0.0],
            0.05,
            0.0,
            1.0,
            false,
            2000
        ));
        assert_eq!(rm.ps_at, 1000);
        assert_eq!(rm.ps_kept, 0);
        assert_eq!(rm.ps_given, 0);
        assert_eq!(h.speed_calls, 0);
    }

    #[test]
    fn keep_straight_gives_initial_order_and_records_why_none() {
        let mut h = mock();
        let mut rm = TimingRemote::default();
        let mut c = cfg();
        c.straight_turn_deg = 8.0;
        assert!(!keep_straight(
            &mut h,
            &c,
            &mut rm,
            [1.0, 2.0],
            11.0,
            2.0,
            1.2,
            false,
            4000
        ));
        assert_eq!(rm.ps_given, 1);
        assert_eq!(rm.ps_why[0], 1);
        assert_eq!(rm.ps_at, 4000);
        assert_eq!(rm.ps_target, [11.0, 2.0]);
        assert!(close(rm.ps_dir[0], 1.0));
        assert!(close(rm.ps_dir[1], 0.0));
        assert_eq!(rm.ps_mbr, 1.2);
        assert_eq!(h.speed_calls, 0);
    }

    #[test]
    fn keep_straight_reasons_and_stats() {
        let c = cfg();

        let mut h = mock();
        let mut rm = TimingRemote::default();
        rm.ps_at = 1000;
        rm.ps_dir = [1.0, 0.0];
        rm.ps_target = [10.0, 0.0];
        rm.ps_mbr = 0.5;
        h.speed = 0.0;
        assert!(!keep_straight(&mut h, &c, &mut rm, [0.0, 0.0], 10.0, 0.0, 0.5, false, 4001));
        assert_eq!(rm.ps_why[1], 1);
        assert_eq!(rm.ps_at, 4001);
        assert_eq!(h.speed_calls, 0);

        let mut h = mock();
        let mut rm = TimingRemote::default();
        rm.ps_at = 1000;
        rm.ps_dir = [1.0, 0.0];
        rm.ps_target = [10.0, 0.0];
        rm.ps_mbr = 0.5;
        h.speed = 0.0;
        assert!(!keep_straight(&mut h, &c, &mut rm, [0.0, 0.0], 0.0, 10.0, 0.5, false, 2000));
        assert_eq!(rm.ps_why[2], 1);
        assert_eq!(h.speed_calls, 1);

        let mut h = mock();
        let mut rm = TimingRemote::default();
        rm.ps_at = 1000;
        rm.ps_dir = [1.0, 0.0];
        rm.ps_target = [1.0, 0.0];
        rm.ps_mbr = 0.5;
        h.speed = 1.0;
        assert!(!keep_straight(&mut h, &c, &mut rm, [0.0, 0.0], 10.0, 0.0, 0.5, false, 2000));
        assert_eq!(rm.ps_why[3], 1);

        let mut h = mock();
        let mut rm = TimingRemote::default();
        rm.ps_at = 1000;
        rm.ps_dir = [1.0, 0.0];
        rm.ps_target = [20.0, 2.0];
        rm.ps_mbr = 0.5;
        h.speed = 0.0;
        assert!(!keep_straight(&mut h, &c, &mut rm, [0.0, 0.0], 30.0, 0.0, 0.5, false, 2000));
        assert_eq!(rm.ps_why[4], 1);

        let mut h = mock();
        let mut rm = TimingRemote::default();
        rm.ps_at = 1000;
        rm.ps_dir = [1.0, 0.0];
        rm.ps_target = [10.0, 0.0];
        rm.ps_mbr = 0.5;
        h.speed = 0.0;
        assert!(!keep_straight(&mut h, &c, &mut rm, [0.0, 0.0], 10.0, 0.0, 2.5, false, 2000));
        assert_eq!(rm.ps_why[6], 1);
        assert_eq!(rm.ps_dead, 0);

        let mut h = mock();
        let mut rm = TimingRemote::default();
        rm.ps_at = 1000;
        rm.ps_dir = [1.0, 0.0];
        rm.ps_target = [10.0, 0.0];
        rm.ps_mbr = -1.0;
        h.speed = 0.1;
        assert!(!keep_straight(&mut h, &c, &mut rm, [0.0, 0.0], 10.0, 0.0, 0.5, false, 1601));
        assert_eq!(rm.ps_why[5], 1);
        assert_eq!(rm.ps_dead, 1);
        assert_eq!(h.speed_calls, 2);
        assert_eq!(rm.ps_given, 1);
    }

    #[test]
    fn keep_straight_keeps_when_order_is_alive_and_counts_kept() {
        let mut h = mock();
        let mut rm = TimingRemote::default();
        rm.ps_at = 1000;
        rm.ps_dir = [1.0, 0.0];
        rm.ps_target = [10.0, 0.0];
        rm.ps_mbr = 0.5;
        h.speed = 1.0;
        assert!(keep_straight(&mut h, &cfg(), &mut rm, [0.0, 0.0], 10.0, 0.0, 0.6, false, 1601));
        assert_eq!(rm.ps_kept, 1);
        assert_eq!(rm.ps_given, 0);
        assert_eq!(h.speed_calls, 2);

        let mut h = mock();
        let mut rm = TimingRemote::default();
        rm.ps_at = 1000;
        rm.ps_dir = [1.0, 0.0];
        rm.ps_target = [10.0, 0.0];
        rm.ps_mbr = -1.0;
        h.speed = 0.1;
        assert!(keep_straight(&mut h, &cfg(), &mut rm, [0.0, 0.0], 10.0, 0.0, 0.1, false, 2000));
        assert_eq!(rm.ps_kept, 1);
        assert_eq!(h.speed_calls, 1);
    }

    #[test]
    fn ahead_room_clamps_and_bypasses() {
        let mut h = mock();
        let mut rm = TimingRemote::default();
        rm.local_clock = true;
        let c = cfg();
        let p = jitter::Params::default();
        assert_eq!(ahead_room(&mut h, &c, &p, &rm, 2000, 500), 500);
        rm.samples.push_back((1000, wire::Pose::default()));
        assert_eq!(ahead_room(&mut h, &c, &p, &rm, 2000, 500), 500);
        assert_eq!(ahead_room(&mut h, &c, &p, &rm, 2000, 800), 500);
        assert_eq!(ahead_room(&mut h, &c, &p, &rm, 4000, 800), 0);
        let mut c2 = cfg();
        c2.ahead_cap = false;
        assert_eq!(ahead_room(&mut h, &c2, &p, &rm, 4000, 900), 900);
    }

    #[test]
    fn delay_step_respects_gates_sender_interval_and_lateness() {
        let c = cfg();
        let p = jitter::Params::default();
        let mut lateness = BTreeMap::new();

        let mut rm = TimingRemote::default();
        rm.local_clock = true;
        delay_step(&c, &p, &mut rm, &mut lateness, 100);
        assert_eq!(rm.delay.ms, -1.0);
        rm.local_clock = false;
        let mut c2 = cfg();
        c2.adaptive_delay = false;
        delay_step(&c2, &p, &mut rm, &mut lateness, 100);
        assert_eq!(rm.delay.ms, -1.0);

        let pose0 = wire::Pose::default();
        for i in 0..4u32 {
            rm.samples.push_back((i * 50, pose0.clone()));
        }
        delay_step(&c, &p, &mut rm, &mut lateness, 100);
        assert_eq!(rm.delay.ms, 120.0);
        assert_eq!(rm.delay.at, 100);

        let mut rm2 = TimingRemote::default();
        rm2.owner = 9;
        let mut l = jitter::Lateness::default();
        for _ in 0..5 {
            l.add(300, 50, 10);
        }
        lateness.insert(9, l);
        rm2.samples.push_back((0, pose0.clone()));
        rm2.samples.push_back((50, pose0));
        delay_step(&c, &p, &mut rm2, &mut lateness, 200);
        assert_eq!(rm2.delay.ms, 360.0);

        let mut l2 = jitter::Lateness::default();
        for _ in 0..5 {
            l2.add(900, 50, 10);
        }
        lateness.insert(9, l2);
        let mut rm3 = TimingRemote::default();
        rm3.owner = 9;
        delay_step(&c, &p, &mut rm3, &mut lateness, 300);
        assert_eq!(rm3.delay.ms, 400.0);
    }

    #[test]
    fn motion_step_timeline_off_copies_motion_and_clears_queue() {
        let mut h = mock();
        let mut c = cfg();
        c.motion_timeline = false;
        let p = jitter::Params::default();
        let mut rm = TimingRemote::default();
        rm.motion.motion = 3;
        rm.have_motion = true;
        rm.motion_shown.motion = 1;
        rm.have_motion_shown = false;
        rm.motion_q.push_back(anim::TimedMotion {
            t: 10,
            came: 0,
            m: anim::MotionNode::default(),
        });
        motion_step(&mut h, &c, &p, &mut rm, 5000);
        assert!(rm.motion_q.is_empty());
        assert_eq!(rm.motion_shown.motion, 3);
        assert!(rm.have_motion_shown);
        assert_eq!(h.shared_calls, 0);

        rm.have_motion = false;
        rm.motion.motion = 5;
        motion_step(&mut h, &c, &p, &mut rm, 5000);
        assert_eq!(rm.motion_shown.motion, 5);
        assert!(!rm.have_motion_shown);
    }

    #[test]
    fn motion_step_timeline_pops_due_nodes_and_marks_shown() {
        let mut h = mock();
        let c = cfg();
        let p = jitter::Params::default();
        let mut rm = TimingRemote::default();
        rm.local_clock = true;
        let mut m1 = anim::MotionNode::default();
        m1.motion = 2;
        let mut m2 = anim::MotionNode::default();
        m2.motion = 4;
        rm.motion_q.push_back(anim::TimedMotion {
            t: 3400,
            came: 4000,
            m: m1,
        });
        rm.motion_q.push_back(anim::TimedMotion {
            t: 5000,
            came: 1000,
            m: m2,
        });
        rm.motion_q.push_back(anim::TimedMotion {
            t: 9000,
            came: 4900,
            m: m1,
        });
        motion_step(&mut h, &c, &p, &mut rm, 5000);
        assert_eq!(rm.motion_q.len(), 1);
        assert_eq!(rm.motion_shown.motion, 4);
        assert!(rm.have_motion_shown);

        let mut h2 = mock();
        let mut rm2 = TimingRemote::default();
        rm2.local_clock = true;
        rm2.have_motion_shown = false;
        let mut future = anim::MotionNode::default();
        future.motion = 7;
        rm2.motion_q.push_back(anim::TimedMotion {
            t: 4000,
            came: 4000,
            m: future,
        });
        motion_step(&mut h2, &c, &p, &mut rm2, 5000);
        assert_eq!(rm2.motion_q.len(), 1);
        assert!(!rm2.have_motion_shown);
        assert_eq!(rm2.motion_shown.motion, 0);
    }

    #[test]
    fn pose_at_empty_and_sample_edges() {
        let c = cfg();
        let mut rm = TimingRemote::default();
        assert!(pose_at(&c, &rm, 100).is_none());
        rm.samples.push_back((100, pose([1.0, 0.0, 0.0], 0.0, [0.0; 3])));
        rm.samples.push_back((200, pose([2.0, 0.0, 0.0], 0.0, [0.0; 3])));
        let p = pose_at(&c, &rm, 50).unwrap();
        assert_eq!(p.pos, [1.0, 0.0, 0.0]);
        let p = pose_at(&c, &rm, 100).unwrap();
        assert_eq!(p.pos, [1.0, 0.0, 0.0]);
        let p = pose_at(&c, &rm, 200).unwrap();
        assert_eq!(p.pos, [2.0, 0.0, 0.0]);
        let p = pose_at(&c, &rm, 250).unwrap();
        assert_eq!(p.pos, [2.0, 0.0, 0.0]);
    }

    #[test]
    fn pose_at_middle_uses_hermite_or_straight_fallback() {
        let c = cfg();
        let mut rm = TimingRemote::default();
        let a = pose([0.0, 0.0, 0.0], 0.5, [1.0, 0.0, 0.0]);
        let b = pose([4.0, 0.0, 0.0], 1.5, [1.0, 0.0, 0.0]);
        rm.samples.push_back((100, a.clone()));
        rm.samples.push_back((300, b.clone()));
        let out = pose_at(&c, &rm, 200).unwrap();
        let expected = interp::hermite(a.pos, a.vel, b.pos, b.vel, 0.2, 0.5).unwrap();
        assert!(close(out.pos[0], expected.0[0]));
        assert!(close(out.vel[0], expected.1[0]));
        assert!(close(out.heading, angle_lerp(0.5, 1.5, 0.5)));
        assert_eq!(out.flags, b.flags);
        assert!(!out.has_spin);

        rm.samples.clear();
        rm.samples.push_back((100, pose([0.0, 0.0, 0.0], 0.0, [4.0, 0.0, 0.0])));
        rm.samples.push_back((700, pose([10.0, 0.0, 0.0], 0.0, [6.0, 0.0, 0.0])));
        let out = pose_at(&c, &rm, 400).unwrap();
        assert!(close(out.pos[0], 5.0));
        assert!(close(out.vel[0], 5.0));
    }

    #[test]
    fn pose_at_middle_spin_and_angle_paths() {
        let c = cfg();
        let mut rm = TimingRemote::default();
        let mut a = pose([0.0, 0.0, 0.0], 6.2, [0.0; 3]);
        let mut b = pose([1.0, 0.0, 0.0], 0.1, [0.0; 3]);
        a.has_spin = true;
        a.spin = [1.0, 2.0, 0.5];
        a.rot = [0.1, -0.2];
        b.has_spin = true;
        b.spin = [1.1, 1.9, 0.6];
        b.rot = [0.11, -0.19];
        rm.samples.push_back((100, a.clone()));
        rm.samples.push_back((200, b.clone()));
        let out = pose_at(&c, &rm, 150).unwrap();
        let e0 = interp::hermite_angle(a.rot[0], a.spin[0], b.rot[0], b.spin[0], 0.1, 0.5);
        let e1 = interp::hermite_angle(a.rot[1], a.spin[1], b.rot[1], b.spin[1], 0.1, 0.5);
        let eh = interp::hermite_angle(a.heading, a.spin[2], b.heading, b.spin[2], 0.1, 0.5);
        assert!(close(out.rot[0], e0.0));
        assert!(close(out.spin[0], e0.1));
        assert!(close(out.rot[1], e1.0));
        assert!(close(out.spin[1], e1.1));
        assert!(close(out.heading, eh.0));
        assert!(close(out.spin[2], eh.1));
        assert!(out.has_spin);

        b.has_spin = false;
        rm.samples.clear();
        rm.samples.push_back((100, a.clone()));
        rm.samples.push_back((200, b.clone()));
        let out = pose_at(&c, &rm, 150).unwrap();
        assert!(!out.has_spin);
        assert!(close(out.heading, angle_lerp(6.2, 0.1, 0.5)));
        assert!(close(out.rot[0], angle_lerp(0.1, 0.11, 0.5)));
        assert_eq!(out.spin, b.spin);
    }

    #[test]
    fn pose_at_middle_flags_by_kind_and_half() {
        let c = cfg();
        let mut rm = TimingRemote::default();
        rm.kind = wire::ENTITY_VEHICLE;
        let mut a = pose([0.0; 3], 0.0, [0.0; 3]);
        let mut b = pose([1.0, 0.0, 0.0], 0.0, [0.0; 3]);
        a.flags = 1;
        b.flags = 2;
        rm.samples.push_back((100, a.clone()));
        rm.samples.push_back((200, b.clone()));
        assert_eq!(pose_at(&c, &rm, 140).unwrap().flags, 1);
        assert_eq!(pose_at(&c, &rm, 150).unwrap().flags, 2);
        assert_eq!(pose_at(&c, &rm, 160).unwrap().flags, 2);

        rm.kind = wire::ENTITY_PLAYER;
        a.flags = 3;
        b.flags = 1;
        rm.samples.clear();
        rm.samples.push_back((100, a));
        rm.samples.push_back((200, b));
        assert_eq!(pose_at(&c, &rm, 140).unwrap().flags, 3);
        assert_eq!(pose_at(&c, &rm, 160).unwrap().flags, 1);
    }

    #[test]
    fn pose_at_middle_honours_teleport_marks() {
        let c = cfg();
        let mut rm = TimingRemote::default();
        let a = pose([0.0, 0.0, 0.0], 0.0, [0.0; 3]);
        let b = pose([4.0, 0.0, 0.0], 0.0, [0.0; 3]);
        rm.samples.push_back((100, a.clone()));
        rm.samples.push_back((200, b.clone()));
        rm.teleports.push_back(150);
        assert_eq!(pose_at(&c, &rm, 149).unwrap().pos, a.pos);
        assert_eq!(pose_at(&c, &rm, 150).unwrap().pos, b.pos);
        assert_eq!(pose_at(&c, &rm, 160).unwrap().pos, b.pos);
        rm.teleports.clear();
        let out = pose_at(&c, &rm, 140).unwrap();
        assert!(out.pos[0] > 0.0 && out.pos[0] < 4.0);
    }

    #[test]
    fn pose_at_after_last_vehicle_carry_on_and_heading_turn() {
        let mut c = cfg();
        c.car_predict_ms = 1000;
        let mut rm = TimingRemote::default();
        rm.kind = wire::ENTITY_VEHICLE;
        let mut p = pose([0.0, 0.0, 0.0], 0.2, [10.0, 0.0, 0.0]);
        p.has_spin = true;
        p.spin = [0.0, 0.0, 3.0];
        rm.samples.push_back((1000, p.clone()));
        let out = pose_at(&c, &rm, 2000).unwrap();
        let (cp, cv, _) = interp::carry_on(p.pos, p.vel, 3.0, 1.0, 1.0);
        assert_eq!(out.pos, cp);
        assert_eq!(out.vel, cv);
        assert!(close(out.heading, 0.2 + interp::K_MAX_TURN));

        p.spin = [0.0, 0.0, -3.0];
        rm.samples.clear();
        rm.samples.push_back((1000, p.clone()));
        let out = pose_at(&c, &rm, 2000).unwrap();
        assert!(close(out.heading, 0.2 - interp::K_MAX_TURN));

        p.has_spin = false;
        rm.samples.clear();
        rm.samples.push_back((1000, p.clone()));
        let out = pose_at(&c, &rm, 1500).unwrap();
        let (cp2, cv2, _) = interp::carry_on(p.pos, p.vel, 0.0, 0.5, 1.0);
        assert_eq!(out.pos, cp2);
        assert_eq!(out.vel, cv2);
        assert!(close(out.heading, 0.2));

        p.has_spin = true;
        p.spin = [0.0, 0.0, f32::NAN];
        rm.samples.clear();
        rm.samples.push_back((1000, p.clone()));
        let out = pose_at(&c, &rm, 1500).unwrap();
        let (cp3, _, _) = interp::carry_on(p.pos, p.vel, 0.0, 0.5, 1.0);
        assert_eq!(out.pos, cp3);
        assert!(close(out.heading, 0.2));

        p.spin = [0.0, 0.0, -3.1];
        rm.samples.clear();
        rm.samples.push_back((1000, p));
        let out = pose_at(&c, &rm, 1500).unwrap();
        let (cp4, _, _) = interp::carry_on([0.0; 3], [10.0, 0.0, 0.0], 0.0, 0.5, 1.0);
        assert_eq!(out.pos, cp4);
        assert!(close(out.heading, 0.2));
    }

    #[test]
    fn pose_at_after_last_player_carry_and_flag_clear() {
        let c = cfg();
        let mut rm = TimingRemote::default();
        rm.kind = wire::ENTITY_PLAYER;
        let mut p = pose([0.0, 0.0, 0.0], 0.4, [4.0, 0.0, 0.0]);
        p.flags = 3;
        rm.samples.push_back((1000, p.clone()));
        let out = pose_at(&c, &rm, 1100).unwrap();
        let (pos, vel) = interp::ped_carry(p.pos, p.vel, 0.1, 0.15);
        assert_eq!(out.pos, pos);
        assert_eq!(out.vel, vel);
        assert_eq!(out.flags, 3);

        let out = pose_at(&c, &rm, 1200).unwrap();
        let (pos, vel) = interp::ped_carry(p.pos, p.vel, 0.2, 0.15);
        assert_eq!(out.pos, pos);
        assert_eq!(out.vel, vel);
        assert_eq!(out.flags, 0);
        assert_eq!(out.heading, 0.4);

        let out = pose_at(&c, &rm, 1000).unwrap();
        assert_eq!(out.flags, 3);
        assert_eq!(out.pos, p.pos);
    }

    #[test]
    fn pose_at_after_last_ped_linear_with_cap() {
        let c = cfg();
        let mut rm = TimingRemote::default();
        rm.kind = wire::ENTITY_PED;
        let p = pose([1.0, 2.0, 3.0], 0.7, [2.0, 0.0, 0.0]);
        rm.samples.push_back((1000, p.clone()));
        let out = pose_at(&c, &rm, 1300).unwrap();
        assert!(close(out.pos[0], 1.3));
        assert_eq!(out.pos[1], 2.0);
        assert_eq!(out.vel, p.vel);
        assert_eq!(out.heading, 0.7);
        let out = pose_at(&c, &rm, 1100).unwrap();
        assert!(close(out.pos[0], 1.2));
    }
}
