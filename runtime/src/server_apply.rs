use crate::server_sync::{
    convar_int, server_bool, server_float, server_int, server_switch, Host as SyncHost,
};
use crate::settings::atof_prefix;
use crate::syncrates;
use crate::wire;

pub trait Host: SyncHost {
    fn voice_follow_resources(&mut self);
    fn empty_world(&mut self);
}

#[derive(Clone, Debug, PartialEq)]
pub struct SyncConfig {
    pub delay_ms: i32,
    pub delay_max_ms: i32,
    pub trim_max_m: f32,
    pub ahead_cap: bool,
    pub jump_mode: i32,
    pub walk_catchup: f32,
    pub stand_turn_dps: f32,
    pub stop_ahead: bool,
    pub stop_slide: f32,
    pub stand_turn: bool,
    pub path_aim: bool,
    pub straight_turn_deg: f32,
    pub players_only: bool,
    pub empty_world: bool,
    pub max_dgram_bytes: i32,
    pub npc_outfit_ref: i32,
    pub outfit_ref: i32,
    pub error_blend_ms: i32,
    pub ped_run_on_ms: i32,
    pub car_predict_ms: i32,
    pub traffic_radius: f32,
    pub look_sync: bool,
    pub ladder_sync: bool,
    pub sync_scoreboard: bool,
}

impl Default for SyncConfig {
    fn default() -> Self {
        SyncConfig {
            delay_ms: 70,
            delay_max_ms: 400,
            trim_max_m: 0.0,
            ahead_cap: true,
            jump_mode: 23,
            walk_catchup: 1.25,
            stand_turn_dps: 540.0,
            stop_ahead: true,
            stop_slide: 0.0,
            stand_turn: true,
            path_aim: true,
            straight_turn_deg: 8.0,
            players_only: true,
            empty_world: true,
            max_dgram_bytes: 1200,
            npc_outfit_ref: 0,
            outfit_ref: 0,
            error_blend_ms: 200,
            ped_run_on_ms: 150,
            car_predict_ms: 300,
            traffic_radius: 150.0,
            look_sync: true,
            ladder_sync: true,
            sync_scoreboard: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ServerSyncIni {
    pub delay_max_ms: i32,
    pub max_dgram_bytes: i32,
    pub npc_outfit_ref: i32,
    pub outfit_ref: i32,
    pub traffic_radius: f32,
    pub players_only: i32,
    pub empty_world: i32,
    pub error_blend_ms: i32,
    pub ped_run_on_ms: i32,
    pub car_predict_ms: i32,
    pub ladder_sync: i32,
    pub look_sync: i32,
    pub sync_scoreboard: i32,
    pub jump_style: i32,
    pub walk_catchup: f32,
    pub stand_turn_dps: f32,
    pub stop_ahead: i32,
    pub stop_slide: f32,
    pub stand_turn: i32,
    pub path_aim: i32,
    pub straight_turn_deg: f32,
}

impl Default for ServerSyncIni {
    fn default() -> Self {
        ServerSyncIni {
            delay_max_ms: -1,
            max_dgram_bytes: -1,
            npc_outfit_ref: -1,
            outfit_ref: -1,
            traffic_radius: -1.0,
            players_only: -1,
            empty_world: -1,
            error_blend_ms: -1,
            ped_run_on_ms: -1,
            car_predict_ms: -1,
            ladder_sync: -1,
            look_sync: -1,
            sync_scoreboard: -1,
            jump_style: -1,
            walk_catchup: -1.0,
            stand_turn_dps: -1.0,
            stop_ahead: -1,
            stop_slide: -1.0,
            stand_turn: -1,
            path_aim: -1,
            straight_turn_deg: -1.0,
        }
    }
}

pub struct ServerSyncState {
    pub cfg: SyncConfig,
    pub srv_ini: ServerSyncIni,
    pub ini_ahead_cap: i32,
    pub ini_delay_ms: i32,
    pub ini_trim: f32,
    pub rates: syncrates::Rates,
    pub pose_every: f64,
    pub pose_ms: i32,
    pub srv_ui: crate::serverui::Off,
    pub sync_read_at: u64,
    pub rel_send: wire::RelSend,
}

impl Default for ServerSyncState {
    fn default() -> Self {
        ServerSyncState {
            cfg: SyncConfig::default(),
            srv_ini: ServerSyncIni::default(),
            ini_ahead_cap: -1,
            ini_delay_ms: -1,
            ini_trim: -1.0,
            rates: syncrates::read(|_| String::new()),
            pose_every: 1000.0 / 30.0,
            pose_ms: 33,
            srv_ui: crate::serverui::Off::default(),
            sync_read_at: 0,
            rel_send: wire::RelSend::default(),
        }
    }
}

pub fn apply_server_sync<H: Host>(host: &mut H, st: &mut ServerSyncState, now: u64) {
    if now < st.sync_read_at {
        return;
    }
    st.sync_read_at = now + 1000;
    crate::server_sync::apply_server_ui(host, &mut st.srv_ui);
    host.voice_follow_resources();
    let mut rate_convars = std::collections::BTreeMap::new();
    let all = host.server_convar("vimp_sync_hz");
    rate_convars.insert("vimp_sync_hz".to_string(), all);
    for k in 0..syncrates::KINDS {
        let name = syncrates::spec(k).convar;
        let v = host.server_convar(name);
        rate_convars.insert(name.to_string(), v);
    }
    let rates = syncrates::read(|name| rate_convars.get(name).cloned().unwrap_or_default());
    if rates != st.rates {
        let set = syncrates::list(&rates);
        host.log(format!(
            "sync: rates a second from the server: {}",
            if set.is_empty() { "none (the defaults)" } else { &set }
        ));
        st.rates = rates;
    }
    let hz = st.rates.hz[syncrates::POSE];
    let every = st.rates.every_ms(syncrates::POSE, 10);
    if every != st.pose_every {
        let source = if st.rates.server[syncrates::POSE] {
            "the server's"
        } else {
            "default"
        };
        host.log(format!(
            "sync: poses {} a second, every {:.1} ms ({}; at most one a frame)",
            hz, every, source
        ));
        st.pose_every = every;
        st.pose_ms = ((every + 0.5) as i32).max(1);
    }
    let d = convar_int(host, "vimp_delay_ms", 30, 400);
    if d > 0 {
        if st.ini_delay_ms < 0 {
            st.ini_delay_ms = st.cfg.delay_ms;
        }
        if st.cfg.delay_ms != d {
            host.log(format!(
                "sync: delay {} ms (server's vimp_delay_ms; vimp.ini says {})",
                d, st.ini_delay_ms
            ));
            st.cfg.delay_ms = d;
            st.cfg.delay_max_ms = st.cfg.delay_max_ms.max(d);
        }
    } else if st.ini_delay_ms >= 0 {
        host.log(format!(
            "sync: delay back to vimp.ini's {} ms",
            st.ini_delay_ms
        ));
        st.cfg.delay_ms = st.ini_delay_ms;
        st.ini_delay_ms = -1;
    }
    let tr = host.server_convar("vimp_trim_max_m");
    let mut tm = if tr.is_empty() {
        -1.0f32
    } else {
        atof_prefix(&tr) as f32
    };
    if tm >= 0.0 {
        tm = tm.min(0.05);
        if st.ini_trim < 0.0 {
            st.ini_trim = st.cfg.trim_max_m;
        }
        if (st.cfg.trim_max_m - tm).abs() > 0.0001 {
            host.log(format!(
                "sync: trim_max_m {:.3} (server's vimp_trim_max_m; vimp.ini says {:.3})",
                tm, st.ini_trim
            ));
            st.cfg.trim_max_m = tm;
        }
    } else if st.ini_trim >= 0.0 {
        host.log(format!(
            "sync: trim_max_m back to vimp.ini's {:.3}",
            st.ini_trim
        ));
        st.cfg.trim_max_m = st.ini_trim;
        st.ini_trim = -1.0;
    }
    server_switch(
        host,
        "vimp_ahead_cap",
        "1",
        "0",
        &mut st.cfg.ahead_cap,
        &mut st.ini_ahead_cap,
    );
    server_int(
        host,
        "vimp_jump_style",
        0,
        25,
        &mut st.cfg.jump_mode,
        &mut st.srv_ini.jump_style,
    );
    server_float(
        host,
        "vimp_walk_catchup",
        1.0,
        3.0,
        &mut st.cfg.walk_catchup,
        &mut st.srv_ini.walk_catchup,
    );
    server_float(
        host,
        "vimp_stand_turn_dps",
        30.0,
        3600.0,
        &mut st.cfg.stand_turn_dps,
        &mut st.srv_ini.stand_turn_dps,
    );
    server_bool(
        host,
        "vimp_stop_ahead",
        &mut st.cfg.stop_ahead,
        &mut st.srv_ini.stop_ahead,
    );
    server_float(
        host,
        "vimp_stop_slide",
        0.0,
        2.0,
        &mut st.cfg.stop_slide,
        &mut st.srv_ini.stop_slide,
    );
    server_bool(
        host,
        "vimp_stand_turn",
        &mut st.cfg.stand_turn,
        &mut st.srv_ini.stand_turn,
    );
    server_bool(
        host,
        "vimp_path_aim",
        &mut st.cfg.path_aim,
        &mut st.srv_ini.path_aim,
    );
    server_float(
        host,
        "vimp_straight_turn_deg",
        2.0,
        45.0,
        &mut st.cfg.straight_turn_deg,
        &mut st.srv_ini.straight_turn_deg,
    );
    let mut world_changed = server_bool(
        host,
        "players_only",
        &mut st.cfg.players_only,
        &mut st.srv_ini.players_only,
    );
    world_changed |= server_bool(
        host,
        "empty_world",
        &mut st.cfg.empty_world,
        &mut st.srv_ini.empty_world,
    );
    if world_changed && st.cfg.players_only {
        host.empty_world();
    }
    server_int(
        host,
        "vimp_delay_max_ms",
        100,
        2000,
        &mut st.cfg.delay_max_ms,
        &mut st.srv_ini.delay_max_ms,
    );
    st.cfg.delay_max_ms = st.cfg.delay_max_ms.max(st.cfg.delay_ms);
    server_int(
        host,
        "vimp_max_dgram_bytes",
        512,
        1200,
        &mut st.cfg.max_dgram_bytes,
        &mut st.srv_ini.max_dgram_bytes,
    );
    st.rel_send.rto_mode = true;
    st.rel_send.fast_retransmit = true;
    server_int(
        host,
        "vimp_npc_outfit_ref",
        0,
        2,
        &mut st.cfg.npc_outfit_ref,
        &mut st.srv_ini.npc_outfit_ref,
    );
    server_int(
        host,
        "vimp_player_outfit_ref",
        0,
        2,
        &mut st.cfg.outfit_ref,
        &mut st.srv_ini.outfit_ref,
    );
    server_int(
        host,
        "vimp_error_blend_ms",
        0,
        1000,
        &mut st.cfg.error_blend_ms,
        &mut st.srv_ini.error_blend_ms,
    );
    server_int(
        host,
        "vimp_ped_run_on_ms",
        0,
        250,
        &mut st.cfg.ped_run_on_ms,
        &mut st.srv_ini.ped_run_on_ms,
    );
    server_int(
        host,
        "vimp_car_predict_ms",
        0,
        500,
        &mut st.cfg.car_predict_ms,
        &mut st.srv_ini.car_predict_ms,
    );
    server_float(
        host,
        "vimp_traffic_radius",
        40.0,
        300.0,
        &mut st.cfg.traffic_radius,
        &mut st.srv_ini.traffic_radius,
    );
    server_bool(
        host,
        "vimp_look_sync",
        &mut st.cfg.look_sync,
        &mut st.srv_ini.look_sync,
    );
    server_bool(
        host,
        "vimp_ladder_sync",
        &mut st.cfg.ladder_sync,
        &mut st.srv_ini.ladder_sync,
    );
    server_bool(
        host,
        "vimp_sync_scoreboard",
        &mut st.cfg.sync_scoreboard,
        &mut st.srv_ini.sync_scoreboard,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct Mock {
        convars: BTreeMap<String, String>,
        logs: Vec<String>,
        voice_calls: usize,
        empty_calls: usize,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                convars: BTreeMap::new(),
                logs: Vec::new(),
                voice_calls: 0,
                empty_calls: 0,
            }
        }
        fn set(&mut self, name: &str, value: &str) {
            self.convars.insert(name.to_string(), value.to_string());
        }
        fn clear(&mut self, name: &str) {
            self.convars.remove(name);
        }
    }

    impl SyncHost for Mock {
        fn server_convar(&mut self, name: &str) -> String {
            self.convars.get(name).cloned().unwrap_or_default()
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    impl Host for Mock {
        fn voice_follow_resources(&mut self) {
            self.voice_calls += 1;
        }
        fn empty_world(&mut self) {
            self.empty_calls += 1;
        }
    }

    #[test]
    fn throttle_calls_voice_once_per_second_and_defaults_silent() {
        let mut m = Mock::new();
        let mut st = ServerSyncState::default();
        apply_server_sync(&mut m, &mut st, 100);
        assert_eq!(m.voice_calls, 1);
        assert_eq!(st.sync_read_at, 1100);
        assert!(m.logs.is_empty());
        assert!(st.rel_send.rto_mode && st.rel_send.fast_retransmit);
        assert_eq!(st.rates, syncrates::read(|_| String::new()));

        apply_server_sync(&mut m, &mut st, 1099);
        assert_eq!(m.voice_calls, 1);
        apply_server_sync(&mut m, &mut st, 1100);
        assert_eq!(m.voice_calls, 2);
        assert_eq!(st.sync_read_at, 2100);
    }

    #[test]
    fn rates_change_logs_server_list_and_restore_defaults() {
        let mut m = Mock::new();
        let mut st = ServerSyncState::default();
        m.set("vimp_sync_hz", "20");
        apply_server_sync(&mut m, &mut st, 0);
        assert_eq!(
            m.logs[0],
            "sync: rates a second from the server: npc 20, traffic 20, aim 20, controls 20, motion 20"
        );
        assert_eq!(st.rates.hz[syncrates::NPC], 20);
        assert!(st.rates.server[syncrates::TRAFFIC]);
        assert_eq!(st.rates.hz[syncrates::POSE], 30);
        assert!(!st.rates.server[syncrates::POSE]);
        assert_eq!(st.pose_every, 1000.0 / 30.0);
        assert_eq!(st.pose_ms, 33);

        apply_server_sync(&mut m, &mut st, 1000);
        assert_eq!(m.logs.len(), 1);

        m.clear("vimp_sync_hz");
        apply_server_sync(&mut m, &mut st, 2000);
        assert_eq!(
            m.logs[1],
            "sync: rates a second from the server: none (the defaults)"
        );
        assert_eq!(st.rates, syncrates::read(|_| String::new()));
    }

    #[test]
    fn delay_and_trim_apply_and_restore() {
        let mut m = Mock::new();
        let mut st = ServerSyncState::default();
        m.set("vimp_delay_ms", "120");
        apply_server_sync(&mut m, &mut st, 0);
        assert_eq!(st.cfg.delay_ms, 120);
        assert_eq!(st.cfg.delay_max_ms, 400);
        assert_eq!(st.ini_delay_ms, 70);
        assert_eq!(
            m.logs[0],
            "sync: delay 120 ms (server's vimp_delay_ms; vimp.ini says 70)"
        );
        assert_eq!(m.logs.len(), 1);

        apply_server_sync(&mut m, &mut st, 1000);
        assert_eq!(st.ini_delay_ms, 70);
        assert_eq!(m.logs.len(), 1);

        m.set("vimp_delay_ms", "10");
        apply_server_sync(&mut m, &mut st, 2000);
        assert_eq!(st.cfg.delay_ms, 30);
        assert_eq!(st.ini_delay_ms, 70);
        assert_eq!(
            m.logs[1],
            "sync: delay 30 ms (server's vimp_delay_ms; vimp.ini says 70)"
        );

        m.clear("vimp_delay_ms");
        apply_server_sync(&mut m, &mut st, 3000);
        assert_eq!(st.cfg.delay_ms, 70);
        assert_eq!(st.ini_delay_ms, -1);
        assert_eq!(m.logs[2], "sync: delay back to vimp.ini's 70 ms");

        let mut st = ServerSyncState::default();
        st.cfg.delay_ms = 300;
        st.cfg.delay_max_ms = 250;
        let mut m2 = Mock::new();
        m2.set("vimp_delay_ms", "320");
        apply_server_sync(&mut m2, &mut st, 0);
        assert_eq!(st.cfg.delay_max_ms, 320);

        let mut m3 = Mock::new();
        let mut st = ServerSyncState::default();
        m3.set("vimp_trim_max_m", "0.09");
        apply_server_sync(&mut m3, &mut st, 0);
        assert_eq!(st.cfg.trim_max_m, 0.05);
        assert_eq!(
            m3.logs[0],
            "sync: trim_max_m 0.050 (server's vimp_trim_max_m; vimp.ini says 0.000)"
        );
        m3.set("vimp_trim_max_m", "0.03");
        apply_server_sync(&mut m3, &mut st, 1000);
        assert_eq!(st.cfg.trim_max_m, 0.03);
        assert_eq!(
            m3.logs[1],
            "sync: trim_max_m 0.030 (server's vimp_trim_max_m; vimp.ini says 0.000)"
        );
        m3.clear("vimp_trim_max_m");
        apply_server_sync(&mut m3, &mut st, 2000);
        assert_eq!(st.cfg.trim_max_m, 0.0);
        assert_eq!(st.ini_trim, -1.0);
        assert_eq!(
            m3.logs[2],
            "sync: trim_max_m back to vimp.ini's 0.000"
        );

        m3.set("vimp_trim_max_m", "abc");
        apply_server_sync(&mut m3, &mut st, 3000);
        assert_eq!(st.cfg.trim_max_m, 0.0);
        assert_eq!(st.ini_trim, 0.0);
        assert_eq!(m3.logs.len(), 3);
    }

    #[test]
    fn ahead_cap_jump_style_and_motion_tunables() {
        let mut m = Mock::new();
        let mut st = ServerSyncState::default();
        m.set("vimp_ahead_cap", "0");
        m.set("vimp_jump_style", "99");
        m.set("vimp_walk_catchup", "9");
        m.set("vimp_stand_turn_dps", "10");
        m.set("vimp_stop_ahead", "off");
        m.set("vimp_stop_slide", "5");
        m.set("vimp_stand_turn", "false");
        m.set("vimp_path_aim", "no");
        m.set("vimp_straight_turn_deg", "90");
        apply_server_sync(&mut m, &mut st, 0);
        assert!(!st.cfg.ahead_cap);
        assert_eq!(st.ini_ahead_cap, 1);
        assert_eq!(st.cfg.jump_mode, 25);
        assert_eq!(st.srv_ini.jump_style, 23);
        assert_eq!(st.cfg.walk_catchup, 3.0);
        assert_eq!(st.cfg.stand_turn_dps, 30.0);
        assert!(!st.cfg.stop_ahead);
        assert_eq!(st.cfg.stop_slide, 2.0);
        assert!(!st.cfg.stand_turn);
        assert!(!st.cfg.path_aim);
        assert_eq!(st.cfg.straight_turn_deg, 45.0);
        assert_eq!(
            m.logs,
            vec![
                "sync: vimp_ahead_cap 0 (server's; vimp.ini says 1)",
                "sync: vimp_jump_style 25 (server's; vimp.ini says 23)",
                "sync: vimp_walk_catchup 3.0 (server's; vimp.ini says 1.2)",
                "sync: vimp_stand_turn_dps 30.0 (server's; vimp.ini says 540.0)",
                "sync: vimp_stop_ahead off (server's; vimp.ini says on)",
                "sync: vimp_stop_slide 2.0 (server's; vimp.ini says 0.0)",
                "sync: vimp_stand_turn off (server's; vimp.ini says on)",
                "sync: vimp_path_aim off (server's; vimp.ini says on)",
                "sync: vimp_straight_turn_deg 45.0 (server's; vimp.ini says 8.0)",
            ]
        );

        m.set("vimp_ahead_cap", "1");
        m.set("vimp_jump_style", "7");
        m.set("vimp_walk_catchup", "2.25");
        m.set("vimp_stop_slide", "0.5");
        apply_server_sync(&mut m, &mut st, 1000);
        assert!(st.cfg.ahead_cap);
        assert_eq!(st.cfg.jump_mode, 7);
        assert!((st.cfg.walk_catchup - 2.25).abs() < 1e-5);
        assert_eq!(st.cfg.stop_slide, 0.5);
        assert_eq!(
            &m.logs[9..13],
            &[
                "sync: vimp_ahead_cap 1 (server's; vimp.ini says 1)",
                "sync: vimp_jump_style 7 (server's; vimp.ini says 23)",
                "sync: vimp_walk_catchup 2.2 (server's; vimp.ini says 1.2)",
                "sync: vimp_stop_slide 0.5 (server's; vimp.ini says 0.0)",
            ]
        );
    }

    #[test]
    fn world_mode_calls_empty_world_only_when_players_only() {
        let mut m = Mock::new();
        let mut st = ServerSyncState::default();
        m.set("empty_world", "off");
        apply_server_sync(&mut m, &mut st, 0);
        assert!(!st.cfg.empty_world);
        assert_eq!(m.empty_calls, 1);
        assert_eq!(st.srv_ini.empty_world, 1);
        assert_eq!(
            m.logs[0],
            "sync: empty_world off (server's; vimp.ini says on)"
        );

        apply_server_sync(&mut m, &mut st, 1000);
        assert_eq!(m.empty_calls, 1);

        m.set("empty_world", "on");
        apply_server_sync(&mut m, &mut st, 2000);
        assert!(st.cfg.empty_world);
        assert_eq!(m.empty_calls, 2);

        let mut m2 = Mock::new();
        let mut st2 = ServerSyncState::default();
        m2.set("players_only", "off");
        apply_server_sync(&mut m2, &mut st2, 0);
        assert!(!st2.cfg.players_only);
        assert_eq!(m2.empty_calls, 0);

        m2.set("empty_world", "no");
        apply_server_sync(&mut m2, &mut st2, 1000);
        assert_eq!(m2.empty_calls, 0);

        m2.set("players_only", "yes");
        apply_server_sync(&mut m2, &mut st2, 2000);
        assert!(st2.cfg.players_only);
        assert_eq!(m2.empty_calls, 1);

        m2.set("players_only", "maybe");
        apply_server_sync(&mut m2, &mut st2, 3000);
        assert_eq!(st2.ini_ahead_cap, -1);
        assert_eq!(m2.empty_calls, 1);
    }

    #[test]
    fn network_and_sync_tuning_clamps_and_restores() {
        let mut m = Mock::new();
        let mut st = ServerSyncState::default();
        m.set("vimp_delay_max_ms", "50");
        m.set("vimp_max_dgram_bytes", "50");
        m.set("vimp_npc_outfit_ref", "9");
        m.set("vimp_player_outfit_ref", "9");
        m.set("vimp_error_blend_ms", "9999");
        m.set("vimp_ped_run_on_ms", "9999");
        m.set("vimp_car_predict_ms", "9999");
        m.set("vimp_traffic_radius", "999");
        m.set("vimp_look_sync", "off");
        m.set("vimp_ladder_sync", "0");
        m.set("vimp_sync_scoreboard", "on");
        apply_server_sync(&mut m, &mut st, 0);
        assert_eq!(st.cfg.delay_max_ms, 100);
        assert_eq!(st.cfg.max_dgram_bytes, 512);
        assert_eq!(st.cfg.npc_outfit_ref, 2);
        assert_eq!(st.cfg.outfit_ref, 2);
        assert_eq!(st.cfg.error_blend_ms, 1000);
        assert_eq!(st.cfg.ped_run_on_ms, 250);
        assert_eq!(st.cfg.car_predict_ms, 500);
        assert_eq!(st.cfg.traffic_radius, 300.0);
        assert!(!st.cfg.look_sync);
        assert!(!st.cfg.ladder_sync);
        assert!(st.cfg.sync_scoreboard);
        assert_eq!(
            m.logs,
            vec![
                "sync: vimp_delay_max_ms 100 (server's; vimp.ini says 400)",
                "sync: vimp_max_dgram_bytes 512 (server's; vimp.ini says 1200)",
                "sync: vimp_npc_outfit_ref 2 (server's; vimp.ini says 0)",
                "sync: vimp_player_outfit_ref 2 (server's; vimp.ini says 0)",
                "sync: vimp_error_blend_ms 1000 (server's; vimp.ini says 200)",
                "sync: vimp_ped_run_on_ms 250 (server's; vimp.ini says 150)",
                "sync: vimp_car_predict_ms 500 (server's; vimp.ini says 300)",
                "sync: vimp_traffic_radius 300.0 (server's; vimp.ini says 150.0)",
                "sync: vimp_look_sync off (server's; vimp.ini says on)",
                "sync: vimp_ladder_sync off (server's; vimp.ini says on)",
                "sync: vimp_sync_scoreboard on (server's; vimp.ini says off)",
            ]
        );

        for k in [
            "vimp_delay_max_ms",
            "vimp_max_dgram_bytes",
            "vimp_npc_outfit_ref",
            "vimp_player_outfit_ref",
            "vimp_error_blend_ms",
            "vimp_ped_run_on_ms",
            "vimp_car_predict_ms",
            "vimp_traffic_radius",
            "vimp_look_sync",
            "vimp_ladder_sync",
            "vimp_sync_scoreboard",
        ] {
            m.clear(k);
        }
        apply_server_sync(&mut m, &mut st, 1000);
        let d = st.cfg.delay_max_ms;
        assert_eq!(d, 400);
        assert_eq!(st.cfg.max_dgram_bytes, 1200);
        assert_eq!(st.cfg.npc_outfit_ref, 0);
        assert_eq!(st.cfg.outfit_ref, 0);
        assert_eq!(st.cfg.error_blend_ms, 200);
        assert_eq!(st.cfg.ped_run_on_ms, 150);
        assert_eq!(st.cfg.car_predict_ms, 300);
        assert_eq!(st.cfg.traffic_radius, 150.0);
        assert!(st.cfg.look_sync);
        assert!(st.cfg.ladder_sync);
        assert!(!st.cfg.sync_scoreboard);
        assert_eq!(st.srv_ini.delay_max_ms, -1);
        assert_eq!(st.srv_ini.traffic_radius, -1.0);
        assert_eq!(
            m.logs[11],
            "sync: vimp_delay_max_ms back to vimp.ini's 400"
        );
        assert_eq!(
            m.logs[21],
            "sync: vimp_sync_scoreboard back to vimp.ini's off"
        );

        let mut st2 = ServerSyncState::default();
        st2.cfg.delay_ms = 250;
        let mut m2 = Mock::new();
        m2.set("vimp_delay_max_ms", "150");
        apply_server_sync(&mut m2, &mut st2, 0);
        assert_eq!(st2.cfg.delay_max_ms, 250);
    }

    #[test]
    fn ui_off_application_also_runs_each_call() {
        let mut m = Mock::new();
        let mut st = ServerSyncState::default();
        m.set("vimp_ui_badge", "off");
        m.set("vimp_game_hud", "off");
        apply_server_sync(&mut m, &mut st, 0);
        assert!(st.srv_ui.is_off(crate::serverui::Part::Badge));
        assert_eq!(
            m.logs[0],
            "ui: off on this server: badge (resources it does not run, or its vimp_builtin_ui / vimp_ui_* convars)"
        );
        assert_eq!(m.voice_calls, 1);
        assert_eq!(st.rel_send.rto_mode, true);
        assert_eq!(st.rel_send.fast_retransmit, true);
    }
}
