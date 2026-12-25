use crate::screenproj;

pub const K_FALLBACK_YAW_I: i32 = 2;
pub const K_FALLBACK_PITCH_I: i32 = 0;
pub const K_FALLBACK_RAD: bool = true;
pub const K_FALLBACK_SIGN: f32 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProjCand {
    pub yaw_i: i32,
    pub pitch_i: i32,
    pub rad: bool,
    pub yaw_sign: f32,
    pub score: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projected {
    pub inside: bool,
    pub sx: f32,
    pub sy: f32,
}

pub struct ProjState {
    pub cands: Vec<ProjCand>,
    pub proj: i32,
    pub cal_frames: i32,
    pub cal_done: bool,
    pub cal_last_log: u64,
    pub native: screenproj::Health,
}

impl Default for ProjState {
    fn default() -> ProjState {
        ProjState {
            cands: Vec::new(),
            proj: -1,
            cal_frames: 0,
            cal_done: false,
            cal_last_log: 0,
            native: screenproj::Health::default(),
        }
    }
}

pub trait Host {
    fn cam_coord(&mut self) -> [f32; 3];
    fn cam_rot(&mut self, which: i32) -> [f32; 3];
    fn cam_fov(&mut self) -> f32;
    fn entity_coords(&mut self, ped: u64) -> [f32; 3];
    fn log(&mut self, line: String);
    fn game_version(&mut self) -> u32;
    fn screen_coord(&mut self, w: [f32; 3]) -> Option<(f32, f32, bool)>;
}

pub fn comp(v: [f32; 3], i: i32) -> f32 {
    match i {
        0 => v[0],
        1 => v[1],
        _ => v[2],
    }
}

pub fn cam_yaw_rad<H: Host>(host: &mut H, state: &ProjState) -> f32 {
    let rot = host.cam_rot(2);
    if state.proj >= 0 && (state.proj as usize) < state.cands.len() {
        let c = state.cands[state.proj as usize];
        return comp(rot, c.yaw_i) * (if c.rad { 1.0f32 } else { 0.01745329252f32 }) * c.yaw_sign;
    }
    rot[2]
}

pub fn project_with(
    c: &ProjCand,
    w: [f32; 3],
    cam: [f32; 3],
    rot: [f32; 3],
    fov: f32,
) -> Option<Projected> {
    let k = if c.rad { 1.0f32 } else { 0.01745329252f32 };
    let yaw = comp(rot, c.yaw_i) * k * c.yaw_sign;
    let pitch = comp(rot, c.pitch_i) * k;
    let fwd = [
        -(yaw.sin() * pitch.cos()),
        yaw.cos() * pitch.cos(),
        pitch.sin(),
    ];
    let right = [yaw.cos(), yaw.sin(), 0.0f32];
    let up = [
        right[1] * fwd[2] - right[2] * fwd[1],
        right[2] * fwd[0] - right[0] * fwd[2],
        right[0] * fwd[1] - right[1] * fwd[0],
    ];
    let d = [w[0] - cam[0], w[1] - cam[1], w[2] - cam[2]];
    let zf = d[0] * fwd[0] + d[1] * fwd[1] + d[2] * fwd[2];
    if zf < 0.2 {
        return None;
    }
    let th = (fov * 0.5f32 * 0.01745329252f32).tan();
    let aspect = 16.0f32 / 9.0f32;
    let nx = (d[0] * right[0] + d[1] * right[1] + d[2] * right[2]) / (zf * th * aspect);
    let ny = (d[0] * up[0] + d[1] * up[1] + d[2] * up[2]) / (zf * th);
    let sx = 0.5f32 + nx * 0.5f32;
    let sy = 0.5f32 - ny * 0.5f32;
    Some(Projected {
        inside: (0.0f32..=1.0f32).contains(&sx) && (0.0f32..=1.0f32).contains(&sy),
        sx,
        sy,
    })
}

pub fn cam_now<H: Host>(host: &mut H) -> ([f32; 3], [f32; 3], f32) {
    let cam = host.cam_coord();
    let rot = host.cam_rot(2);
    let mut fov = host.cam_fov();
    if fov > 0.2f32 && fov < 3.2f32 {
        fov *= 57.2957795f32;
    }
    if !(fov > 1.0f32 && fov < 170.0f32) {
        fov = 50.0f32;
    }
    (cam, rot, fov)
}

pub fn calibrate<H: Host>(host: &mut H, state: &mut ProjState, me: u64, now: u64) {
    if state.cal_done {
        return;
    }
    if state.cands.is_empty() {
        for y in 0..3 {
            for p in 0..3 {
                if p != y {
                    for r in 0..2 {
                        for sgn in 0..2 {
                            state.cands.push(ProjCand {
                                yaw_i: y,
                                pitch_i: p,
                                rad: r == 1,
                                yaw_sign: if sgn == 0 { 1.0f32 } else { -1.0f32 },
                                score: 0,
                            });
                        }
                    }
                }
            }
        }
    }
    let mut head = host.entity_coords(me);
    head[2] += 0.6f32;
    let (cam, rot, fov) = cam_now(host);
    let dx = head[0] - cam[0];
    let dy = head[1] - cam[1];
    if dx * dx + dy * dy < 1.0f32 {
        return;
    }
    state.cal_frames += 1;
    for c in state.cands.iter_mut() {
        if let Some(p) = project_with(c, head, cam, rot, fov) {
            if p.inside && (p.sx - 0.5f32).abs() < 0.15f32 && p.sy > 0.15f32 && p.sy < 0.85f32 {
                c.score += 1;
            }
        }
    }
    if now.wrapping_sub(state.cal_last_log) > 5000 {
        state.cal_last_log = now;
        host.log(format!(
            "tags: cam rot {:.2} {:.2} {:.2} fov {:.1}, cam {:.1} {:.1} {:.1}, head {:.1} {:.1} {:.1}",
            rot[0], rot[1], rot[2], fov, cam[0], cam[1], cam[2], head[0], head[1], head[2]
        ));
    }
    if state.cal_frames < 300 {
        return;
    }
    let mut best = 0usize;
    for i in 1..state.cands.len() {
        if state.cands[i].score > state.cands[best].score {
            best = i;
        }
    }
    let b = state.cands[best];
    if b.score < state.cal_frames / 2 {
        host.log(format!(
            "tags: no reading keeps our head in the middle (best {} of {} frames); trying again",
            b.score, state.cal_frames
        ));
        for c in state.cands.iter_mut() {
            c.score = 0;
        }
        state.cal_frames = 0;
        return;
    }
    state.proj = best as i32;
    state.cal_done = true;
    let axes = ["x", "y", "z"];
    host.log(format!(
        "tags: calibrated: yaw = rot.{}{}, pitch = rot.{}, {} ({} of {} frames)",
        axes[b.yaw_i as usize],
        if b.yaw_sign < 0.0f32 { " (negated)" } else { "" },
        axes[b.pitch_i as usize],
        if b.rad { "radians" } else { "degrees" },
        b.score,
        state.cal_frames
    ));
}

pub fn native_screen<H: Host>(
    host: &mut H,
    state: &mut ProjState,
    w: [f32; 3],
    own_on: bool,
    sx: &mut f32,
    sy: &mut f32,
) -> bool {
    if state.native.state == screenproj::State::Off {
        return own_on;
    }
    if host.game_version() != screenproj::BUILD {
        state.native.state = screenproj::State::Off;
        host.log(
            "tags: another game build: the game's screen projection is left alone, ours is used"
                .to_string(),
        );
        return own_on;
    }
    let (nx, ny, on) = match host.screen_coord(w) {
        None => {
            state.native.state = screenproj::State::Off;
            host.log(
                "tags: the game's screen projection raised an exception: ours is used from now on"
                    .to_string(),
            );
            return own_on;
        }
        Some(v) => v,
    };
    let before = state.native.state;
    let use_it = screenproj::judge(
        &mut state.native,
        on,
        nx,
        ny,
        screenproj::well_inside(own_on, *sx, *sy),
    );
    if state.native.state != before {
        if state.native.state == screenproj::State::Answers {
            host.log(format!(
                "tags: placed by the game's screen projection (first answer {:.3} {:.3})",
                nx, ny
            ));
        } else {
            host.log(format!(
                "tags: the game's screen projection did not answer in {} frames: ours is used",
                screenproj::MISS_LIMIT
            ));
        }
    }
    if !use_it {
        return own_on;
    }
    if !on {
        return false;
    }
    *sx = nx;
    *sy = ny;
    true
}

pub fn world_to_screen<H: Host>(
    host: &mut H,
    state: &mut ProjState,
    w: [f32; 3],
    sx: &mut f32,
    sy: &mut f32,
) -> bool {
    let (cam, rot, fov) = cam_now(host);
    let found = ProjCand {
        yaw_i: K_FALLBACK_YAW_I,
        pitch_i: K_FALLBACK_PITCH_I,
        rad: K_FALLBACK_RAD,
        yaw_sign: K_FALLBACK_SIGN,
        score: 0,
    };
    let cand = if state.proj >= 0 && (state.proj as usize) < state.cands.len() {
        &state.cands[state.proj as usize]
    } else {
        &found
    };
    let own = match project_with(cand, w, cam, rot, fov) {
        Some(p) => {
            *sx = p.sx;
            *sy = p.sy;
            p.inside
        }
        None => false,
    };
    native_screen(host, state, w, own, sx, sy)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        cam: [f32; 3],
        rot: [f32; 3],
        rot_args: Vec<i32>,
        fov: f32,
        head: [f32; 3],
        version: u32,
        screen: Option<(f32, f32, bool)>,
        screen_calls: Vec<[f32; 3]>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                cam: [0.0; 3],
                rot: [0.0; 3],
                rot_args: Vec::new(),
                fov: 90.0,
                head: [0.0; 3],
                version: screenproj::BUILD,
                screen: Some((0.25, 0.75, true)),
                screen_calls: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn cam_coord(&mut self) -> [f32; 3] {
            self.cam
        }
        fn cam_rot(&mut self, which: i32) -> [f32; 3] {
            self.rot_args.push(which);
            self.rot
        }
        fn cam_fov(&mut self) -> f32 {
            self.fov
        }
        fn entity_coords(&mut self, _ped: u64) -> [f32; 3] {
            self.head
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn game_version(&mut self) -> u32 {
            self.version
        }
        fn screen_coord(&mut self, w: [f32; 3]) -> Option<(f32, f32, bool)> {
            self.screen_calls.push(w);
            self.screen
        }
    }

    fn found() -> ProjCand {
        ProjCand {
            yaw_i: K_FALLBACK_YAW_I,
            pitch_i: K_FALLBACK_PITCH_I,
            rad: K_FALLBACK_RAD,
            yaw_sign: K_FALLBACK_SIGN,
            score: 0,
        }
    }

    #[test]
    fn comp_selects_axis_and_defaults_to_z() {
        let v = [1.0, 2.0, 3.0];
        assert_eq!(comp(v, 0), 1.0);
        assert_eq!(comp(v, 1), 2.0);
        assert_eq!(comp(v, 2), 3.0);
        assert_eq!(comp(v, 9), 3.0);
        assert_eq!(comp(v, -1), 3.0);
    }

    #[test]
    fn project_with_center_outside_and_behind() {
        let c = found();
        let p = project_with(&c, [0.0, 10.0, 0.0], [0.0; 3], [0.0; 3], 90.0).unwrap();
        assert!(p.inside);
        assert!((p.sx - 0.5).abs() < 1e-6);
        assert!((p.sy - 0.5).abs() < 1e-6);

        let p2 = project_with(&c, [20.0, 10.0, 0.0], [0.0; 3], [0.0; 3], 90.0).unwrap();
        assert!(!p2.inside);
        assert!((p2.sx - 1.0625).abs() < 1e-5);
        assert!((p2.sy - 0.5).abs() < 1e-6);

        assert!(project_with(&c, [0.0, -1.0, 0.0], [0.0; 3], [0.0; 3], 90.0).is_none());
        assert!(project_with(&c, [0.0, 0.19, 0.0], [0.0; 3], [0.0; 3], 90.0).is_none());
    }

    #[test]
    fn project_with_rotates_with_yaw_pitch_and_sign() {
        let c = ProjCand {
            yaw_i: 2,
            pitch_i: 0,
            rad: true,
            yaw_sign: 1.0,
            score: 0,
        };
        let p = project_with(
            &c,
            [-10.0, 0.0, 0.0],
            [0.0; 3],
            [0.0, 0.0, 1.57079632679],
            90.0,
        )
        .unwrap();
        assert!(p.inside);
        assert!((p.sx - 0.5).abs() < 1e-5);
        assert!((p.sy - 0.5).abs() < 1e-5);

        let c2 = ProjCand {
            yaw_i: 2,
            pitch_i: 0,
            rad: false,
            yaw_sign: -1.0,
            score: 0,
        };
        let p2 = project_with(
            &c2,
            [10.0, 0.0, 0.0],
            [0.0; 3],
            [0.0, 0.0, 90.0],
            90.0,
        )
        .unwrap();
        assert!(p2.inside);
        assert!((p2.sx - 0.5).abs() < 1e-5);
        assert!((p2.sy - 0.5).abs() < 1e-5);
    }

    #[test]
    fn cam_now_reads_cam_and_normalises_fov() {
        let mut h = Mock::new();
        h.cam = [1.0, 2.0, 3.0];
        h.rot = [4.0, 5.0, 6.0];
        h.fov = 1.0;
        let (cam, rot, fov) = cam_now(&mut h);
        assert_eq!(cam, [1.0, 2.0, 3.0]);
        assert_eq!(rot, [4.0, 5.0, 6.0]);
        assert!((fov - 57.2957795).abs() < 1e-4);
        assert_eq!(h.rot_args, vec![2]);

        h.fov = 50.0;
        assert_eq!(cam_now(&mut h).2, 50.0);
        h.fov = 0.1;
        assert_eq!(cam_now(&mut h).2, 50.0);
        h.fov = 200.0;
        assert_eq!(cam_now(&mut h).2, 50.0);
        h.fov = 1.5;
        assert!((cam_now(&mut h).2 - 85.943672).abs() < 1e-3);
    }

    #[test]
    fn cam_yaw_rad_uses_candidate_or_rot_z() {
        let mut h = Mock::new();
        h.rot = [10.0, 20.0, 30.0];
        let mut state = ProjState::default();
        assert_eq!(cam_yaw_rad(&mut h, &state), 30.0);

        state.cands.push(ProjCand {
            yaw_i: 1,
            pitch_i: 2,
            rad: false,
            yaw_sign: -1.0,
            score: 0,
        });
        state.proj = 0;
        let expected = 20.0f32 * 0.01745329252f32 * -1.0f32;
        assert!((cam_yaw_rad(&mut h, &state) - expected).abs() < 1e-5);

        state.proj = 3;
        assert_eq!(cam_yaw_rad(&mut h, &state), 30.0);
    }

    #[test]
    fn calibrate_populates_candidates_and_skips_close_head() {
        let mut h = Mock::new();
        h.head = [0.5, 0.0, 0.0];
        let mut state = ProjState::default();
        calibrate(&mut h, &mut state, 7, 1000);
        assert_eq!(state.cands.len(), 24);
        assert_eq!(state.cal_frames, 0);
        assert!(!state.cal_done);
        assert_eq!(state.proj, -1);
        assert!(h.logs.is_empty());
        assert_eq!(
            state.cands[0],
            ProjCand {
                yaw_i: 0,
                pitch_i: 1,
                rad: false,
                yaw_sign: 1.0,
                score: 0
            }
        );
        assert_eq!(
            state.cands[1],
            ProjCand {
                yaw_i: 0,
                pitch_i: 1,
                rad: false,
                yaw_sign: -1.0,
                score: 0
            }
        );
        assert_eq!(
            state.cands[2],
            ProjCand {
                yaw_i: 0,
                pitch_i: 1,
                rad: true,
                yaw_sign: 1.0,
                score: 0
            }
        );
        assert_eq!(
            state.cands[23],
            ProjCand {
                yaw_i: 2,
                pitch_i: 1,
                rad: true,
                yaw_sign: -1.0,
                score: 0
            }
        );
    }

    #[test]
    fn calibrate_logs_camera_every_five_seconds_and_stops_when_done() {
        let mut h = Mock::new();
        h.head = [0.0, 10.0, 0.0];
        h.rot = [0.0, 0.0, 0.0];
        let mut state = ProjState {
            cands: vec![found()],
            ..ProjState::default()
        };
        calibrate(&mut h, &mut state, 7, 5000);
        assert_eq!(state.cal_frames, 1);
        assert!(h.logs.is_empty());
        calibrate(&mut h, &mut state, 7, 5001);
        assert_eq!(state.cal_frames, 2);
        assert_eq!(
            h.logs,
            vec!["tags: cam rot 0.00 0.00 0.00 fov 90.0, cam 0.0 0.0 0.0, head 0.0 10.0 0.6"]
        );
        calibrate(&mut h, &mut state, 7, 6000);
        assert_eq!(h.logs.len(), 1);

        state.cal_done = true;
        state.cal_frames = 99;
        calibrate(&mut h, &mut state, 7, 20000);
        assert_eq!(state.cal_frames, 99);
        assert_eq!(h.logs.len(), 1);
    }

    #[test]
    fn calibrate_retries_when_no_reading_keeps_the_head_centred() {
        let mut h = Mock::new();
        h.head = [10.0, 10.0, 0.0];
        let mut state = ProjState {
            cands: vec![found()],
            ..ProjState::default()
        };
        for i in 0..300 {
            calibrate(&mut h, &mut state, 7, 1000 + i);
        }
        assert!(!state.cal_done);
        assert_eq!(state.proj, -1);
        assert_eq!(state.cal_frames, 0);
        assert_eq!(state.cands[0].score, 0);
        assert_eq!(
            h.logs.last().unwrap(),
            "tags: no reading keeps our head in the middle (best 0 of 300 frames); trying again"
        );
    }

    #[test]
    fn calibrate_picks_the_highest_score_and_logs_the_axes() {
        let mut h = Mock::new();
        h.head = [0.0, 10.0, 0.0];
        h.rot = [0.2, 0.7, 2.0];
        let mut state = ProjState::default();
        for i in 0..300 {
            calibrate(&mut h, &mut state, 7, 1000 + i);
        }
        assert!(state.cal_done);
        assert_eq!(state.cal_frames, 300);
        let mut best = 0usize;
        for i in 1..state.cands.len() {
            if state.cands[i].score > state.cands[best].score {
                best = i;
            }
        }
        assert_eq!(state.proj, best as i32);
        let b = state.cands[best];
        assert!(b.score >= 150);
        let axes = ["x", "y", "z"];
        let expected = format!(
            "tags: calibrated: yaw = rot.{}{}, pitch = rot.{}, {} ({} of 300 frames)",
            axes[b.yaw_i as usize],
            if b.yaw_sign < 0.0 { " (negated)" } else { "" },
            axes[b.pitch_i as usize],
            if b.rad { "radians" } else { "degrees" },
            b.score
        );
        assert_eq!(h.logs.last().unwrap(), &expected);

        let frames = state.cal_frames;
        calibrate(&mut h, &mut state, 7, 9000);
        assert_eq!(state.cal_frames, frames);
    }

    #[test]
    fn native_screen_turns_off_on_old_build_or_fault() {
        let mut h = Mock::new();
        let mut state = ProjState::default();
        state.native.state = screenproj::State::Off;
        let mut sx = 0.5;
        let mut sy = 0.5;
        assert!(native_screen(&mut h, &mut state, [0.0; 3], true, &mut sx, &mut sy));
        assert!(h.screen_calls.is_empty());

        state.native = screenproj::Health::default();
        h.version = 1;
        assert!(!native_screen(&mut h, &mut state, [0.0; 3], false, &mut sx, &mut sy));
        assert_eq!(state.native.state, screenproj::State::Off);
        assert_eq!(
            h.logs,
            vec!["tags: another game build: the game's screen projection is left alone, ours is used"]
        );
        assert!(h.screen_calls.is_empty());

        state.native = screenproj::Health::default();
        h.version = screenproj::BUILD;
        h.screen = None;
        assert!(native_screen(&mut h, &mut state, [0.0; 3], true, &mut sx, &mut sy));
        assert_eq!(state.native.state, screenproj::State::Off);
        assert_eq!(
            h.logs.last().unwrap(),
            "tags: the game's screen projection raised an exception: ours is used from now on"
        );
    }

    #[test]
    fn native_screen_trusts_answers_and_logs_transition() {
        let mut h = Mock::new();
        let mut state = ProjState::default();
        let mut sx = 0.5;
        let mut sy = 0.5;
        let on = native_screen(&mut h, &mut state, [3.0, 4.0, 5.0], true, &mut sx, &mut sy);
        assert!(on);
        assert_eq!(state.native.state, screenproj::State::Answers);
        assert_eq!((sx, sy), (0.25, 0.75));
        assert_eq!(h.screen_calls, vec![[3.0, 4.0, 5.0]]);
        assert_eq!(
            h.logs,
            vec!["tags: placed by the game's screen projection (first answer 0.250 0.750)"]
        );

        h.screen = Some((-1.0, -1.0, false));
        sx = 0.4;
        sy = 0.6;
        assert!(!native_screen(&mut h, &mut state, [0.0; 3], true, &mut sx, &mut sy));
        assert_eq!((sx, sy), (0.4, 0.6));
        assert_eq!(state.native.state, screenproj::State::Answers);
        assert_eq!(h.logs.len(), 1);

        h.screen = Some((9.0, 9.0, false));
        assert!(!native_screen(&mut h, &mut state, [0.0; 3], true, &mut sx, &mut sy));
        assert_eq!((sx, sy), (0.4, 0.6));
        assert_eq!(state.native.state, screenproj::State::Answers);
        h.screen = Some((9.0, 9.0, true));
        assert!(native_screen(&mut h, &mut state, [0.0; 3], true, &mut sx, &mut sy));
        assert_eq!((sx, sy), (0.4, 0.6));
    }

    #[test]
    fn native_screen_gives_up_after_the_miss_limit() {
        let mut h = Mock::new();
        h.screen = Some((0.0, 0.0, false));
        let mut state = ProjState::default();
        let mut sx = 0.5;
        let mut sy = 0.5;
        for _ in 0..screenproj::MISS_LIMIT {
            assert!(native_screen(&mut h, &mut state, [0.0; 3], true, &mut sx, &mut sy));
        }
        assert_eq!(state.native.state, screenproj::State::Off);
        assert_eq!(
            h.logs,
            vec!["tags: the game's screen projection did not answer in 120 frames: ours is used"]
        );
        h.screen_calls.clear();
        assert!(!native_screen(&mut h, &mut state, [0.0; 3], false, &mut sx, &mut sy));
        assert!(h.screen_calls.is_empty());
    }

    #[test]
    fn world_to_screen_builds_fallback_and_calibrated_views() {
        let mut h = Mock::new();
        let mut state = ProjState::default();
        state.native.state = screenproj::State::Off;
        let mut sx = 0.0;
        let mut sy = 0.0;
        assert!(world_to_screen(&mut h, &mut state, [0.0, 10.0, 0.0], &mut sx, &mut sy));
        assert!((sx - 0.5).abs() < 1e-6);
        assert!((sy - 0.5).abs() < 1e-6);
        assert!(!world_to_screen(&mut h, &mut state, [0.0, -1.0, 0.0], &mut sx, &mut sy));
        assert!(!world_to_screen(&mut h, &mut state, [20.0, 10.0, 0.0], &mut sx, &mut sy));

        state.proj = 0;
        state.cands.push(ProjCand {
            yaw_i: 0,
            pitch_i: 2,
            rad: false,
            yaw_sign: 1.0,
            score: 0,
        });
        h.rot = [90.0, 0.0, 0.0];
        assert!(world_to_screen(&mut h, &mut state, [-10.0, 0.0, 0.0], &mut sx, &mut sy));
        assert!((sx - 0.5).abs() < 1e-5);
        assert!((sy - 0.5).abs() < 1e-5);
    }
}
