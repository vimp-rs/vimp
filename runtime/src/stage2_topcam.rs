use crate::stage2_autotest::{at_parts, Autotest, AutotestConfig};

pub const K_TOP_CAM_WAIT_MS: u64 = 15000;
pub const K_TOP_CAM_CHECK_MS: u64 = 1000;
pub const K_TOP_CAM_RETRY_MS: u64 = 3000;
pub const K_TOP_CAM_WAY1_RENDER_MS: u64 = 3500;
pub const K_TOP_CAM_ROW_MS: u64 = 100;
pub const K_TOP_CAM_HEIGHT: f32 = 0.6;
pub const K_TOP_CAM_SPREAD: f32 = 1.5;
pub const K_TOP_CAM_FOV: f32 = 60.0;
pub const K_CAM_HASH: u32 = 0x0192_86A9;
pub const K_CAM_ORDER: i32 = 2;
pub const K_CAM_PITCH: f32 = -1.5708;
pub const K_CAM_PITCH_DEG: f32 = -90.0;
pub const K_TRACK_HEADER: &str = "t_ms,part,me_x,me_y,copy_x,copy_y,want_x,want_y,cam_x,cam_y,cam_h";

#[derive(Debug, Clone, PartialEq)]
pub struct TopCam {
    pub cam: i32,
    pub tried: bool,
    pub since: u64,
    pub way: i32,
    pub way_at: u64,
    pub last_check: u64,
    pub rendering: bool,
    pub said: bool,
    pub track_open: bool,
    pub last_row: u64,
}

impl Default for TopCam {
    fn default() -> Self {
        TopCam {
            cam: 0,
            tried: false,
            since: 0,
            way: 1,
            way_at: 0,
            last_check: 0,
            rendering: false,
            said: false,
            track_open: false,
            last_row: 0,
        }
    }
}

impl TopCam {
    pub fn new() -> TopCam {
        TopCam::default()
    }
}

pub trait Host {
    fn log(&mut self, line: String);
    fn entity_coords(&mut self, ent: u64) -> [f32; 3];
    fn create_camera_with_params(
        &mut self,
        hash: u32,
        pos: [f32; 3],
        rot: [f32; 3],
        fov: f32,
        active: bool,
        order: i32,
    ) -> i32;
    fn create_camera(&mut self, hash: u32, active: bool) -> i32;
    fn set_cam_active(&mut self, cam: i32, active: bool);
    fn render_script_cams(&mut self, on: bool);
    fn camera_active(&mut self, cam: i32) -> bool;
    fn camera_rendering(&mut self, cam: i32) -> bool;
    fn final_rendered_cam_coord(&mut self) -> [f32; 3];
    fn destroy_cam(&mut self, cam: i32);
    fn set_cam_coord(&mut self, cam: i32, pos: [f32; 3]);
    fn set_cam_rot(&mut self, cam: i32, rot: [f32; 3], order: i32);
    fn set_cam_fov(&mut self, cam: i32, fov: f32);
    fn mirror_spawned(&mut self) -> bool;
    fn mirror_ped(&mut self) -> u64;
    fn mirror_pose_pos(&mut self, now: u64) -> Option<[f32; 3]>;
    fn trace_csv_compat(&mut self) -> bool;
    fn trace_enabled(&mut self) -> bool;
    fn trace_autotest_tramo(&mut self, part: i32, name: &str, now: u64);
    fn trace_sample_vista(&mut self, now: u64, json: &str);
    fn write_tramo(&mut self, body: String);
    fn open_vista_track(&mut self) -> bool;
    fn write_track_header(&mut self);
    fn write_track(&mut self, row: String);
    fn flush_track(&mut self);
}

pub fn top_cam_step<H: Host>(
    host: &mut H,
    tc: &mut TopCam,
    route: &Autotest,
    cfg: &AutotestConfig,
    me: u64,
    now: u64,
) {
    if tc.since == 0 {
        tc.since = now;
    }
    if now.wrapping_sub(tc.since) < K_TOP_CAM_WAIT_MS {
        return;
    }
    if tc.cam == 0 {
        if tc.tried || tc.way > 3 {
            return;
        }
        tc.tried = true;
        let at = host.entity_coords(me);
        if tc.way <= 1 {
            host.log(format!(
                "top_cam: way {}: calling CREATE_CAMERA_WITH_PARAMS (DEFAULT_SCRIPTED_CAMERA)",
                tc.way
            ));
            tc.cam = host.create_camera_with_params(
                K_CAM_HASH,
                [at[0], at[1], at[2] + cfg.top_cam],
                [K_CAM_PITCH, 0.0, 0.0],
                K_TOP_CAM_FOV,
                false,
                K_CAM_ORDER,
            );
        } else {
            host.log(format!(
                "top_cam: way {}: calling CREATE_CAMERA (DEFAULT_SCRIPTED_CAMERA, active)",
                tc.way
            ));
            tc.cam = host.create_camera(K_CAM_HASH, true);
        }
        host.log(format!(
            "top_cam: camera {}; calling SET_CAM_ACTIVE and RENDER_SCRIPT_CAMS",
            tc.cam
        ));
        if tc.cam == 0 {
            return;
        }
        host.set_cam_active(tc.cam, true);
        host.render_script_cams(true);
        host.log(format!("top_cam: on, {:.0} m up", cfg.top_cam));
        tc.way_at = now;
    }
    if now.wrapping_sub(tc.last_check) > K_TOP_CAM_CHECK_MS && !route.done {
        tc.last_check = now;
        let me3 = host.entity_coords(me);
        let fc = host.final_rendered_cam_coord();
        let act = host.camera_active(tc.cam);
        let ren = host.camera_rendering(tc.cam);
        let now_r = fc[2] - me3[2] > cfg.top_cam * K_TOP_CAM_HEIGHT;
        if now_r != tc.rendering || now.wrapping_sub(tc.way_at) < K_TOP_CAM_WAY1_RENDER_MS {
            host.log(format!(
                "top_cam: way {}: active {} rendering {}, final camera at {:.1} {:.1} {:.1} ({:.1} m over us)",
                tc.way,
                act as i32,
                ren as i32,
                fc[0],
                fc[1],
                fc[2],
                fc[2] - me3[2]
            ));
        }
        tc.rendering = now_r;
        if !tc.rendering
            && now.wrapping_sub(tc.way_at) > K_TOP_CAM_RETRY_MS
            && tc.way < 3
        {
            host.log(format!(
                "top_cam: way {} did not take the screen; next way",
                tc.way
            ));
            host.render_script_cams(false);
            host.destroy_cam(tc.cam);
            tc.cam = 0;
            tc.tried = false;
            tc.way += 1;
            return;
        }
    }
    if tc.way == 1 && !route.done {
        host.render_script_cams(true);
    }
    let a = host.entity_coords(me);
    let mut mid = a;
    let mut spread = 0.0f32;
    let mr_spawned = host.mirror_spawned();
    let mr_ped = if mr_spawned { host.mirror_ped() } else { 0 };
    if mr_spawned {
        let b = host.entity_coords(mr_ped);
        mid = [
            (a[0] + b[0]) / 2.0,
            (a[1] + b[1]) / 2.0,
            (a[2] + b[2]) / 2.0,
        ];
        spread = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    }
    let mut h = cfg.top_cam + spread * K_TOP_CAM_SPREAD;
    if cfg.vista && route.part >= 0 {
        mid = [route.origin[0], route.origin[1] + 8.0, route.origin[2]];
        h = cfg.top_cam;
        if !tc.said {
            tc.said = true;
            host.log(format!(
                "top_cam: fixed at {:.2} {:.2}, {:.1} m over {:.2}, looking straight down, fov 60",
                mid[0], mid[1], h, mid[2]
            ));
        }
    }
    if route.done {
        host.log("top_cam: off (the game's camera again)".to_string());
        host.render_script_cams(false);
        host.set_cam_active(tc.cam, false);
        host.destroy_cam(tc.cam);
        tc.cam = 0;
        return;
    }
    host.set_cam_coord(tc.cam, [mid[0], mid[1], mid[2] + h]);
    host.set_cam_rot(
        tc.cam,
        if tc.way == 3 {
            [K_CAM_PITCH_DEG, 0.0, 0.0]
        } else {
            [K_CAM_PITCH, 0.0, 0.0]
        },
        2,
    );
    host.set_cam_fov(tc.cam, K_TOP_CAM_FOV);

    if !cfg.vista || route.part < 0 {
        return;
    }
    if now.wrapping_sub(tc.last_row) < K_TOP_CAM_ROW_MS {
        return;
    }
    tc.last_row = now;
    let csv_sidecar = host.trace_csv_compat() || !host.trace_enabled();
    if !tc.track_open && csv_sidecar {
        tc.track_open = host.open_vista_track();
        if tc.track_open {
            host.write_track_header();
        }
    }
    let parts = at_parts(cfg);
    let part_name = if (route.part as usize) < parts.len() {
        parts[route.part as usize].name
    } else {
        "fin"
    };
    if host.trace_enabled() {
        host.trace_autotest_tramo(route.part, part_name, now);
    }
    host.write_tramo(format!("{} {} @{}", route.part, part_name, now));
    let mut cx = 0.0f32;
    let mut cy = 0.0f32;
    let mut wx = 0.0f32;
    let mut wy = 0.0f32;
    if mr_spawned {
        let b = host.entity_coords(mr_ped);
        cx = b[0];
        cy = b[1];
        if let Some(p) = host.mirror_pose_pos(now) {
            wx = p[0];
            wy = p[1];
        }
    }
    let vista_data = format!(
        "{{\"t_wall_ms\":{},\"part\":{},\"me_x\":{:.2},\"me_y\":{:.2},\"copy_x\":{:.2},\"copy_y\":{:.2},\"want_x\":{:.2},\"want_y\":{:.2},\"cam_x\":{:.2},\"cam_y\":{:.2},\"cam_h\":{:.1}}}",
        now, route.part, a[0], a[1], cx, cy, wx, wy, mid[0], mid[1], h
    );
    host.trace_sample_vista(now, &vista_data);
    if tc.track_open {
        host.write_track(format!(
            "{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.1}",
            now, route.part, a[0], a[1], cx, cy, wx, wy, mid[0], mid[1], h
        ));
        host.flush_track();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        logs: Vec<String>,
        me_pos: [f32; 3],
        ped_pos: [f32; 3],
        mirror_spawn: bool,
        mirror_ped: u64,
        pose_pos: Option<[f32; 3]>,
        fc: [f32; 3],
        act: bool,
        ren: bool,
        create_params: Vec<(u32, [f32; 3], [f32; 3], f32, bool, i32)>,
        create_active_calls: u32,
        create_active_args: Vec<(u32, bool)>,
        created_params_cam: i32,
        created_active_cam: i32,
        cam_active: Vec<(i32, bool)>,
        render_calls: Vec<bool>,
        destroyed: Vec<i32>,
        cam_coords: Vec<(i32, [f32; 3])>,
        cam_rots: Vec<(i32, [f32; 3], i32)>,
        cam_fovs: Vec<(i32, f32)>,
        csv_compat: bool,
        trace_on: bool,
        tramos: Vec<(i32, String, u64)>,
        vista_samples: Vec<(u64, String)>,
        tramo_files: Vec<String>,
        open_ok: bool,
        open_calls: u32,
        headers: u32,
        track_rows: Vec<String>,
        flushes: u32,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                logs: Vec::new(),
                me_pos: [1.0, 2.0, 3.0],
                ped_pos: [4.0, 6.0, 0.0],
                mirror_spawn: false,
                mirror_ped: 99,
                pose_pos: None,
                fc: [0.0, 0.0, 0.0],
                act: true,
                ren: true,
                create_params: Vec::new(),
                create_active_calls: 0,
                create_active_args: Vec::new(),
                created_params_cam: 5,
                created_active_cam: 6,
                cam_active: Vec::new(),
                render_calls: Vec::new(),
                destroyed: Vec::new(),
                cam_coords: Vec::new(),
                cam_rots: Vec::new(),
                cam_fovs: Vec::new(),
                csv_compat: false,
                trace_on: false,
                tramos: Vec::new(),
                vista_samples: Vec::new(),
                tramo_files: Vec::new(),
                open_ok: true,
                open_calls: 0,
                headers: 0,
                track_rows: Vec::new(),
                flushes: 0,
            }
        }
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn entity_coords(&mut self, ent: u64) -> [f32; 3] {
            if ent == self.mirror_ped && self.mirror_spawn {
                self.ped_pos
            } else {
                self.me_pos
            }
        }
        fn create_camera_with_params(
            &mut self,
            hash: u32,
            pos: [f32; 3],
            rot: [f32; 3],
            fov: f32,
            active: bool,
            order: i32,
        ) -> i32 {
            self.create_params.push((hash, pos, rot, fov, active, order));
            self.created_params_cam
        }
        fn create_camera(&mut self, hash: u32, active: bool) -> i32 {
            self.create_active_calls += 1;
            self.create_active_args.push((hash, active));
            self.created_active_cam
        }
        fn set_cam_active(&mut self, cam: i32, active: bool) {
            self.cam_active.push((cam, active));
        }
        fn render_script_cams(&mut self, on: bool) {
            self.render_calls.push(on);
        }
        fn camera_active(&mut self, _cam: i32) -> bool {
            self.act
        }
        fn camera_rendering(&mut self, _cam: i32) -> bool {
            self.ren
        }
        fn final_rendered_cam_coord(&mut self) -> [f32; 3] {
            self.fc
        }
        fn destroy_cam(&mut self, cam: i32) {
            self.destroyed.push(cam);
        }
        fn set_cam_coord(&mut self, cam: i32, pos: [f32; 3]) {
            self.cam_coords.push((cam, pos));
        }
        fn set_cam_rot(&mut self, cam: i32, rot: [f32; 3], order: i32) {
            self.cam_rots.push((cam, rot, order));
        }
        fn set_cam_fov(&mut self, cam: i32, fov: f32) {
            self.cam_fovs.push((cam, fov));
        }
        fn mirror_spawned(&mut self) -> bool {
            self.mirror_spawn
        }
        fn mirror_ped(&mut self) -> u64 {
            self.mirror_ped
        }
        fn mirror_pose_pos(&mut self, _now: u64) -> Option<[f32; 3]> {
            self.pose_pos
        }
        fn trace_csv_compat(&mut self) -> bool {
            self.csv_compat
        }
        fn trace_enabled(&mut self) -> bool {
            self.trace_on
        }
        fn trace_autotest_tramo(&mut self, part: i32, name: &str, now: u64) {
            self.tramos.push((part, name.to_string(), now));
        }
        fn trace_sample_vista(&mut self, now: u64, json: &str) {
            self.vista_samples.push((now, json.to_string()));
        }
        fn write_tramo(&mut self, body: String) {
            self.tramo_files.push(body);
        }
        fn open_vista_track(&mut self) -> bool {
            self.open_calls += 1;
            self.open_ok
        }
        fn write_track_header(&mut self) {
            self.headers += 1;
            self.track_rows.push(format!("H:{}", K_TRACK_HEADER));
        }
        fn write_track(&mut self, row: String) {
            self.track_rows.push(row);
        }
        fn flush_track(&mut self) {
            self.flushes += 1;
        }
    }

    #[test]
    fn way1_waits_fifteen_seconds_creates_camera_and_tracks_midpoint() {
        let mut h = Mock::new();
        let mut tc = TopCam::new();
        let route = Autotest::new();
        let mut cfg = AutotestConfig::default();
        cfg.top_cam = 28.0;
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 1000);
        assert_eq!(tc.since, 1000);
        assert!(h.logs.is_empty());
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 15999);
        assert!(h.logs.is_empty());
        assert_eq!(tc.cam, 0);

        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 16000);
        assert_eq!(tc.cam, 5);
        assert!(tc.tried);
        assert_eq!(
            h.create_params,
            vec![(
                0x0192_86A9,
                [1.0, 2.0, 31.0],
                [-1.5708, 0.0, 0.0],
                60.0,
                false,
                2
            )]
        );
        assert_eq!(h.cam_active, vec![(5, true)]);
        assert_eq!(h.render_calls, vec![true, true]);
        assert_eq!(tc.way_at, 16000);
        assert_eq!(tc.last_check, 16000);
        assert_eq!(
            h.logs,
            vec![
                "top_cam: way 1: calling CREATE_CAMERA_WITH_PARAMS (DEFAULT_SCRIPTED_CAMERA)",
                "top_cam: camera 5; calling SET_CAM_ACTIVE and RENDER_SCRIPT_CAMS",
                "top_cam: on, 28 m up",
                "top_cam: way 1: active 1 rendering 1, final camera at 0.0 0.0 0.0 (-3.0 m over us)",
            ]
        );
        assert_eq!(h.cam_coords, vec![(5, [1.0, 2.0, 31.0])]);
        assert_eq!(h.cam_rots, vec![(5, [-1.5708, 0.0, 0.0], 2)]);
        assert_eq!(h.cam_fovs, vec![(5, 60.0)]);
        assert!(!tc.rendering);

        let mut h2 = Mock::new();
        h2.mirror_spawn = true;
        h2.me_pos = [0.0, 0.0, 10.0];
        h2.ped_pos = [6.0, 8.0, 20.0];
        let mut tc2 = TopCam::new();
        tc2.since = 1;
        top_cam_step(&mut h2, &mut tc2, &route, &cfg, 50, 20000);
        assert_eq!(h2.cam_coords, vec![(5, [3.0, 4.0, 15.0 + 28.0 + 15.0])]);
        assert!(h2.logs.contains(&"top_cam: way 1: active 1 rendering 1, final camera at 0.0 0.0 0.0 (-10.0 m over us)".to_string()));
    }

    #[test]
    fn way1_failure_destroys_camera_and_next_way_creates_active_camera() {
        let mut h = Mock::new();
        let mut tc = TopCam::new();
        let route = Autotest::new();
        let mut cfg = AutotestConfig::default();
        cfg.top_cam = 28.0;
        tc.since = 1;
        tc.cam = 5;
        tc.tried = true;
        tc.way = 1;
        tc.way_at = 1000;
        tc.last_check = 0;
        tc.rendering = false;
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 16000);
        assert_eq!(tc.cam, 0);
        assert!(!tc.tried);
        assert_eq!(tc.way, 2);
        assert_eq!(
            h.logs,
            vec!["top_cam: way 1 did not take the screen; next way"]
        );
        assert_eq!(h.render_calls, vec![false]);
        assert_eq!(h.destroyed, vec![5]);
        assert!(h.cam_coords.is_empty());

        h.logs.clear();
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 16001);
        assert_eq!(h.create_active_calls, 1);
        assert_eq!(h.create_active_args, vec![(0x0192_86A9, true)]);
        assert_eq!(tc.cam, 6);
        assert!(tc.tried);
        assert_eq!(tc.way_at, 16001);
        assert_eq!(tc.last_check, 16000);
        assert_eq!(
            h.logs,
            vec![
                "top_cam: way 2: calling CREATE_CAMERA (DEFAULT_SCRIPTED_CAMERA, active)",
                "top_cam: camera 6; calling SET_CAM_ACTIVE and RENDER_SCRIPT_CAMS",
                "top_cam: on, 28 m up",
            ]
        );
        assert_eq!(h.cam_coords, vec![(6, [1.0, 2.0, 31.0])]);
        assert_eq!(h.cam_rots, vec![(6, [-1.5708, 0.0, 0.0], 2)]);
        assert_eq!(h.render_calls, vec![false, true]);

        h.logs.clear();
        h.fc = [0.0, 0.0, 50.0];
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 18002);
        assert_eq!(tc.last_check, 18002);
        assert!(tc.rendering);
        assert_eq!(
            h.logs,
            vec!["top_cam: way 2: active 1 rendering 1, final camera at 0.0 0.0 50.0 (47.0 m over us)"]
        );
        assert_eq!(h.cam_rots.len(), 2);

        let mut h3 = Mock::new();
        let mut tc3 = TopCam::new();
        tc3.since = 1;
        tc3.cam = 6;
        tc3.tried = true;
        tc3.way = 3;
        tc3.way_at = 1000;
        tc3.last_check = 50000;
        top_cam_step(&mut h3, &mut tc3, &route, &cfg, 50, 50000);
        assert_eq!(h3.cam_rots, vec![(6, [-90.0, 0.0, 0.0], 2)]);
        assert!(h3.logs.is_empty());
        assert_eq!(tc3.cam, 6);
    }

    #[test]
    fn done_turns_off_and_destroys_camera_once() {
        let mut h = Mock::new();
        let mut tc = TopCam::new();
        let mut route = Autotest::new();
        let mut cfg = AutotestConfig::default();
        cfg.top_cam = 28.0;
        tc.since = 1;
        tc.cam = 5;
        tc.tried = true;
        tc.way = 1;
        tc.way_at = 1000;
        tc.last_check = 20000;
        route.done = true;
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 20000);
        assert_eq!(tc.cam, 0);
        assert_eq!(h.logs, vec!["top_cam: off (the game's camera again)"]);
        assert_eq!(h.render_calls, vec![false]);
        assert_eq!(h.cam_active, vec![(5, false)]);
        assert_eq!(h.destroyed, vec![5]);
        assert!(h.cam_coords.is_empty());

        h.logs.clear();
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 20001);
        assert!(h.logs.is_empty());
        assert!(h.destroyed.len() == 1);
    }

    #[test]
    fn vista_fixed_camera_logs_once_and_writes_track_json_and_tramo_rows() {
        let mut h = Mock::new();
        let mut tc = TopCam::new();
        let mut route = Autotest::new();
        let mut cfg = AutotestConfig::default();
        cfg.vista = true;
        cfg.top_cam = 28.0;
        route.part = 1;
        route.origin = [10.0, 20.0, 30.0];
        tc.since = 1;
        tc.cam = 5;
        tc.tried = true;
        tc.way = 1;
        tc.way_at = 1000;
        tc.last_check = 20000;
        h.mirror_spawn = true;
        h.pose_pos = Some([4.5, 6.5, 0.0]);
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 20000);
        assert_eq!(tc.last_row, 20000);
        assert!(tc.said);
        assert_eq!(h.open_calls, 1);
        assert_eq!(h.headers, 1);
        assert_eq!(tc.cam, 5);
        assert_eq!(h.cam_coords, vec![(5, [10.0, 28.0, 58.0])]);
        assert_eq!(
            h.logs,
            vec!["top_cam: fixed at 10.00 28.00, 28.0 m over 30.00, looking straight down, fov 60"]
        );
        assert!(h.tramos.is_empty());
        assert_eq!(h.tramo_files, vec!["1 walk (8 m square) @20000"]);
        let expect_row = "20000,1,1.00,2.00,4.00,6.00,4.50,6.50,10.00,28.00,28.0";
        assert_eq!(
            h.track_rows,
            vec![
                format!("H:{}", K_TRACK_HEADER),
                expect_row.to_string()
            ]
        );
        assert_eq!(h.flushes, 1);
        assert_eq!(
            h.vista_samples,
            vec![(
                20000,
                "{\"t_wall_ms\":20000,\"part\":1,\"me_x\":1.00,\"me_y\":2.00,\"copy_x\":4.00,\"copy_y\":6.00,\"want_x\":4.50,\"want_y\":6.50,\"cam_x\":10.00,\"cam_y\":28.00,\"cam_h\":28.0}"
                    .to_string()
            )]
        );
        assert_eq!(h.cam_rots, vec![(5, [-1.5708, 0.0, 0.0], 2)]);
        assert_eq!(h.render_calls, vec![true]);

        h.logs.clear();
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 20050);
        assert_eq!(h.track_rows.len(), 2);
        assert_eq!(h.vista_samples.len(), 1);
        assert_eq!(h.tramo_files.len(), 1);
        assert_eq!(tc.last_row, 20000);
        assert_eq!(h.cam_coords.len(), 2);

        h.trace_on = true;
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 20100);
        assert_eq!(h.tramos, vec![(1, "walk (8 m square)".to_string(), 20100)]);
        assert_eq!(h.open_calls, 1);
        assert_eq!(h.track_rows.len(), 3);
        assert!(!h.logs.iter().any(|l| l.starts_with("top_cam: fixed")));
    }

    #[test]
    fn vista_requires_part_started_and_track_open_retries_with_sidecar() {
        let mut h = Mock::new();
        let mut tc = TopCam::new();
        let mut route = Autotest::new();
        let mut cfg = AutotestConfig::default();
        cfg.vista = true;
        cfg.top_cam = 28.0;
        route.part = -1;
        tc.since = 1;
        tc.cam = 5;
        tc.tried = true;
        tc.way = 1;
        tc.way_at = 1000;
        tc.last_check = 20000;
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 20000);
        assert!(!tc.said);
        assert!(h.vista_samples.is_empty());
        assert!(h.tramo_files.is_empty());
        assert_eq!(h.open_calls, 0);
        assert_eq!(h.cam_coords.len(), 1);

        route.part = 0;
        route.origin = [0.0, 0.0, 5.0];
        h.csv_compat = false;
        h.trace_on = true;
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 20000);
        assert!(tc.said);
        assert_eq!(tc.last_row, 20000);
        assert_eq!(h.open_calls, 0);
        assert!(!tc.track_open);
        assert_eq!(h.headers, 0);
        assert!(h.tramo_files[0].starts_with("0 "));
        assert_eq!(h.vista_samples.len(), 1);
        assert_eq!(h.tramos.len(), 1);

        h.trace_on = false;
        h.open_ok = false;
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 20100);
        assert_eq!(h.open_calls, 1);
        assert!(!tc.track_open);
        assert_eq!(h.headers, 0);
        assert_eq!(tc.last_row, 20100);
        assert_eq!(h.tramo_files.len(), 2);
        assert_eq!(h.vista_samples.len(), 2);

        h.open_ok = true;
        h.csv_compat = true;
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 20200);
        assert_eq!(h.open_calls, 2);
        assert!(tc.track_open);
        assert_eq!(h.headers, 1);
        h.logs.clear();
        top_cam_step(&mut h, &mut tc, &route, &cfg, 50, 20300);
        assert_eq!(h.open_calls, 2);
        assert_eq!(h.track_rows.len(), 3);
        assert_eq!(h.track_rows[0], format!("H:{}", K_TRACK_HEADER));
        assert_eq!(h.track_rows[1], "20200,0,1.00,2.00,0.00,0.00,0.00,0.00,0.00,8.00,28.0");
        assert_eq!(h.track_rows[2], "20300,0,1.00,2.00,0.00,0.00,0.00,0.00,0.00,8.00,28.0");
        assert_eq!(h.flushes, 2);
    }
}
