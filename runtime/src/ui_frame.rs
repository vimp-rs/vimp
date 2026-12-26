use crate::netlost;
use crate::runtime::JoinProgress;
use crate::serverui::{self, Off};
use vimp_ui::palette::{DANGER, OK};
use vimp_ui::{BadgeView, JoinScreenView, Theme};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct JoinState {
    pub join_hide_after: u64,
    pub join_screen_done: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct JoinOpen<'a> {
    pub me_valid: bool,
    pub my_id: i32,
    pub lost: &'a netlost::Watch,
    pub refused: bool,
    pub scripts: bool,
    pub join_busy: bool,
    pub loading_screen_active: bool,
    pub screen_faded_in: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct JoinCfg<'a> {
    pub server: &'a str,
    pub player: &'a str,
    pub scripts: bool,
}

pub fn world_ready(me_valid: bool, loading_screen_active: bool, screen_faded_in: bool) -> bool {
    me_valid && !loading_screen_active && screen_faded_in
}

pub fn join_screen_open(state: &mut JoinState, input: &JoinOpen<'_>, now: u64) -> bool {
    if input.lost.lost_since != 0 && !input.lost.dropped {
        return false;
    }
    if input.refused {
        return true;
    }
    if input.my_id < 0 && !input.lost.dropped {
        state.join_hide_after = 0;
        return true;
    }
    if input.my_id >= 0 {
        if state.join_screen_done {
            return false;
        }
        if input.scripts && input.join_busy {
            state.join_hide_after = 0;
            return true;
        }
        if !world_ready(input.me_valid, input.loading_screen_active, input.screen_faded_in) {
            state.join_hide_after = 0;
            return true;
        }
        if state.join_hide_after == 0 {
            state.join_hide_after = now.wrapping_add(800);
        }
        if now < state.join_hide_after {
            return true;
        }
        state.join_screen_done = true;
        return false;
    }
    false
}

pub fn join_screen_view(
    cfg: &JoinCfg<'_>,
    refused: &str,
    my_id: i32,
    connecting: &str,
    progress: &JoinProgress,
    world_ready: bool,
    now: u64,
) -> JoinScreenView {
    let jp = if cfg.scripts {
        progress.clone()
    } else {
        JoinProgress::default()
    };
    let mut j = JoinScreenView {
        phase: 0,
        server: cfg.server.to_string(),
        player: cfg.player.to_string(),
        headline: String::new(),
        detail: String::new(),
        progress: 0.0,
        resource_count: jp.resource_count,
        log: jp.log.clone(),
    };
    if !refused.is_empty() {
        j.phase = 5;
        j.headline = "CONNECTION REFUSED".to_string();
        j.detail = refused.to_string();
    } else if my_id < 0 {
        if j.log.is_empty() {
            j.log.push(format!("Connecting to {}", cfg.server));
            j.log.push("Sending handshake...".to_string());
        }
        if !connecting.is_empty() {
            j.phase = 1;
            j.headline = "CONNECTING".to_string();
            j.detail = connecting.to_string();
            j.progress = 0.18
                + 0.07
                    * (0.5 + 0.5 * ((now % 2400) as f32 / 2400.0 * 3.14159_f32).sin());
            j.log.push(connecting.to_string());
        } else {
            j.phase = 0;
            j.headline = "FETCHING SERVER".to_string();
            j.detail = "Contacting the server and waiting for a slot...".to_string();
            j.progress = 0.1
                + 0.06
                    * (0.5 + 0.5 * ((now % 1800) as f32 / 1800.0 * 3.14159_f32).sin());
        }
    } else if cfg.scripts && progress.busy {
        let res_n = progress.resource_count.max(1);
        let dl = (progress.file_count as f32 / (res_n * 3 + 1) as f32).min(1.0);
        let st = progress.started_count as f32 / res_n as f32;
        j.progress = 0.22 + 0.48 * dl + 0.28 * st;
        if progress.started_count < progress.resource_count {
            j.phase = 2;
            j.headline = if progress.started_count == 0 {
                "DOWNLOADING RESOURCES".to_string()
            } else {
                "LOADING RESOURCES".to_string()
            };
            if !progress.current.is_empty() {
                j.detail = progress.current.clone();
            } else {
                j.detail = format!(
                    "{} files from {} resources",
                    progress.file_count, progress.resource_count
                );
            }
        } else {
            j.phase = 3;
            j.headline = "STARTING RESOURCES".to_string();
            j.detail = format!(
                "{} / {} resources",
                progress.started_count, progress.resource_count
            );
        }
        if j.log.is_empty() {
            j.log.push("Requesting resources...".to_string());
        }
    } else {
        j.phase = 4;
        j.headline = "ENTERING WORLD".to_string();
        j.detail = if world_ready {
            "Almost there...".to_string()
        } else {
            "Loading map and assets...".to_string()
        };
        j.progress = if world_ready { 0.97 } else { 0.88 };
        if j.log.is_empty() {
            j.log.push("Handshake complete".to_string());
        }
    }
    j
}

#[derive(Debug, Clone, Copy)]
pub struct LiftCfg {
    pub map_key: i32,
    pub map_lift: i32,
    pub map_show_ms: i32,
    pub map_lift_vehicle: bool,
    pub map_lift_car: i32,
    pub unit: f32,
}

impl Default for LiftCfg {
    fn default() -> Self {
        LiftCfg {
            map_key: 0,
            map_lift: 0,
            map_show_ms: 0,
            map_lift_vehicle: false,
            map_lift_car: 0,
            unit: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LiftState {
    pub map_until: u64,
    pub map_key_down: bool,
    pub in_car: bool,
    pub last: u64,
    pub bottom_lift: f32,
}

fn unit(unit: f32, v: f32) -> f32 {
    (v * unit).round()
}

pub trait Host {
    fn game_in_front(&mut self) -> bool;
    fn key_down(&mut self, vk: i32) -> bool;
    fn ped_in_any_vehicle(&mut self) -> bool;
    fn notify(&mut self, strong: &str, rest: &str, colour: u32);
    fn badge(&mut self, view: &BadgeView);
    fn ask_server_version(&mut self, version: bool);
    fn log(&mut self, line: String);
}

pub fn lift_over_map<H: Host>(
    host: &mut H,
    state: &mut LiftState,
    cfg: &LiftCfg,
    typing: bool,
    menu_open: bool,
    now: u64,
) {
    if cfg.map_key != 0 && cfg.map_lift > 0 {
        let down = host.game_in_front()
            && !typing
            && !menu_open
            && host.key_down(cfg.map_key);
        if down {
            state.map_until = now.wrapping_add(cfg.map_show_ms as u64);
        }
        if down && !state.map_key_down {
            host.log(format!(
                "hud: the minimap key, the badge and the chat go up for {} ms",
                cfg.map_show_ms
            ));
        }
        state.map_key_down = down;
    }
    let mut in_car = false;
    if cfg.map_lift_vehicle && cfg.map_lift_car > 0 {
        let inside = host.ped_in_any_vehicle();
        in_car = inside;
        if inside != state.in_car {
            host.log(format!(
                "hud: {} a vehicle: the badge and the chat {}",
                if inside { "in" } else { "out of" },
                if inside {
                    "go up over its minimap"
                } else {
                    "come back down"
                }
            ));
        }
        state.in_car = inside;
    }
    let dt = if state.last != 0 && now > state.last {
        ((now - state.last) as f32 / 1000.0).min(0.1)
    } else {
        0.0
    };
    state.last = now;
    let goal = if in_car {
        unit(
            cfg.unit,
            cfg.map_lift_car
                .max(if now < state.map_until { cfg.map_lift } else { 0 }) as f32,
        )
    } else if now < state.map_until {
        unit(cfg.unit, cfg.map_lift as f32)
    } else {
        0.0
    };
    let step = unit(cfg.unit, 1400.0) * dt;
    let y = state.bottom_lift;
    state.bottom_lift = if (goal - y).abs() <= step {
        goal
    } else if goal > y {
        y + step
    } else {
        y - step
    };
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BadgeState {
    pub link: i32,
    pub link_since: u64,
    pub server_ver_asked: bool,
}

pub struct BadgeInput<'a> {
    pub dropped: bool,
    pub refused: &'a str,
    pub my_id: i32,
    pub last_pong: u64,
    pub connecting: &'a str,
    pub server: &'a str,
    pub name: &'a str,
    pub ping: i32,
    pub server_ver: &'a str,
    pub version: &'a str,
}

fn notice<H: Host>(host: &mut H, srv_ui: &Off, strong: &str, rest: &str, colour: u32) {
    if !srv_ui.is_off(serverui::Part::Notices) {
        host.notify(strong, rest, colour);
    }
    host.log(format!(
        "ui: {}{}{}",
        strong,
        if strong.is_empty() { "" } else { " " },
        rest
    ));
}

pub fn badge_step<H: Host>(
    host: &mut H,
    state: &mut BadgeState,
    lift: &mut LiftState,
    lift_cfg: &LiftCfg,
    srv_ui: &Off,
    typing: bool,
    menu_open: bool,
    input: &BadgeInput<'_>,
    now: u64,
) {
    lift_over_map(host, lift, lift_cfg, typing, menu_open, now);
    let link = if input.dropped {
        4
    } else if !input.refused.is_empty() {
        3
    } else if input.my_id < 0 {
        0
    } else if input.last_pong != 0 && now.wrapping_sub(input.last_pong) > 6000 {
        2
    } else {
        1
    };
    if link != state.link {
        match link {
            1 => {
                if state.link != 1 {
                    notice(
                        host,
                        srv_ui,
                        "",
                        &format!("Connected to {}", input.server),
                        OK,
                    );
                }
            }
            2 => notice(
                host,
                srv_ui,
                "",
                "Lost the connection to the server",
                DANGER,
            ),
            3 => notice(host, srv_ui, "", "The server refused the connection", DANGER),
            4 => notice(
                host,
                srv_ui,
                "",
                "Disconnected: the server stopped answering",
                DANGER,
            ),
            _ => {}
        }
        state.link = link;
        state.link_since = now;
    }
    if link == 1 && !state.server_ver_asked {
        state.server_ver_asked = true;
        host.ask_server_version(true);
    }
    let mut ver = format!("v{}", input.version);
    let mut ver_warn = false;
    if link == 1 && !input.server_ver.is_empty() && input.server_ver != input.version {
        ver.push_str(&format!(" \u{00b7} server v{}", input.server_ver));
        ver_warn = true;
    }
    let reason = if link == 3 {
        input.refused.to_string()
    } else if link == 0 {
        input.connecting.to_string()
    } else {
        String::new()
    };
    let view = BadgeView {
        link,
        server: input.server.to_string(),
        name: input.name.to_string(),
        reason,
        ping: input.ping,
        ver,
        ver_warn,
    };
    if !srv_ui.is_off(serverui::Part::Badge) {
        host.badge(&view);
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FpsCounter {
    pub since: u64,
    pub frames: u32,
    pub fps: i32,
}

impl FpsCounter {
    pub fn count_frame(&mut self, now: u64) {
        self.frames += 1;
        if self.since == 0 {
            self.since = now;
        }
        if now.wrapping_sub(self.since) >= 1000 {
            self.fps = (self.frames as u64 * 1000 / now.wrapping_sub(self.since)) as i32;
            self.frames = 0;
            self.since = now;
        }
    }
}

pub fn parse_chat_blob(b: &[u8]) -> Option<(u16, String, String)> {
    if b.len() < 2 {
        return None;
    }
    let from = u16::from_le_bytes([b[0], b[1]]);
    let mut at = 2usize;
    let read_str = |at: &mut usize| -> Option<String> {
        if *at + 2 > b.len() {
            return None;
        }
        let n = (b[*at] as usize) | ((b[*at + 1] as usize) << 8);
        if *at + 2 + n > b.len() {
            return None;
        }
        let s = String::from_utf8_lossy(&b[*at + 2..*at + 2 + n]).into_owned();
        *at += 2 + n;
        Some(s)
    };
    let name = read_str(&mut at)?;
    let line = read_str(&mut at)?;
    Some((from, name, line))
}

pub fn on_chat_blob<H: ChatHost>(
    host: &mut H,
    my_id: i32,
    chat_on: bool,
    theme: &Theme,
    b: &[u8],
) {
    let Some((from, name, line)) = parse_chat_blob(b) else {
        return;
    };
    host.log(format!(
        "chat: {}: {}",
        if name.is_empty() { "(server)" } else { &name },
        line
    ));
    if !chat_on {
        return;
    }
    let shown_name = if from != 0 { name } else { String::new() };
    let colour = if i32::from(from) == my_id { theme.sun } else { theme.name_colour(u32::from(from)) };
    host.chat_line(&shown_name, &line, colour);
}

pub trait ChatHost: Host {
    fn chat_line(&mut self, name: &str, line: &str, colour: u32);
}

#[cfg(test)]
mod tests {
    use super::*;
    use vimp_ui::palette::{AQUA, FLAMINGO, SUN};

    struct Mock {
        events: Vec<String>,
        game_in_front: bool,
        keys: Vec<i32>,
        in_vehicle: bool,
        chat: Vec<(String, String, u32)>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                events: Vec::new(),
                game_in_front: true,
                keys: Vec::new(),
                in_vehicle: false,
                chat: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn game_in_front(&mut self) -> bool {
            self.game_in_front
        }
        fn key_down(&mut self, vk: i32) -> bool {
            self.keys.contains(&vk)
        }
        fn ped_in_any_vehicle(&mut self) -> bool {
            self.in_vehicle
        }
        fn notify(&mut self, strong: &str, rest: &str, colour: u32) {
            self.events
                .push(format!("notify {}|{} {:#08X}", strong, rest, colour));
        }
        fn badge(&mut self, view: &BadgeView) {
            self.events.push(format!(
                "badge {} {} {} {} {} {} {} {}",
                view.link,
                view.server,
                view.name,
                view.reason,
                view.ping,
                view.ver,
                view.ver_warn,
                self.events.len()
            ));
        }
        fn ask_server_version(&mut self, version: bool) {
            self.events.push(format!("ask {}", version));
        }
        fn log(&mut self, line: String) {
            self.events.push(format!("log {}", line));
        }
    }

    impl ChatHost for Mock {
        fn chat_line(&mut self, name: &str, line: &str, colour: u32) {
            self.chat.push((name.to_string(), line.to_string(), colour));
        }
    }

    fn open_input(watch: &netlost::Watch) -> JoinOpen<'_> {
        JoinOpen {
            me_valid: true,
            my_id: 7,
            lost: watch,
            refused: false,
            scripts: false,
            join_busy: false,
            loading_screen_active: false,
            screen_faded_in: true,
        }
    }

    #[test]
    fn join_screen_open_tracks_world_ready_hold_and_done() {
        let mut state = JoinState::default();
        let quiet = netlost::Watch::default();
        let mut input = open_input(&quiet);
        input.my_id = -1;
        assert!(join_screen_open(&mut state, &input, 100));
        assert_eq!(state.join_hide_after, 0);

        input.refused = true;
        assert!(join_screen_open(&mut state, &input, 100));

        let watching = netlost::Watch { lost_since: 123, dropped: false };
        input.lost = &watching;
        assert!(!join_screen_open(&mut state, &input, 200));
        input.lost = &quiet;

        input.refused = false;
        input.my_id = 7;
        input.scripts = true;
        input.join_busy = true;
        assert!(join_screen_open(&mut state, &input, 300));
        assert_eq!(state.join_hide_after, 0);

        input.join_busy = false;
        input.screen_faded_in = false;
        assert!(join_screen_open(&mut state, &input, 400));
        assert_eq!(state.join_hide_after, 0);

        input.screen_faded_in = true;
        assert!(join_screen_open(&mut state, &input, 500));
        assert_eq!(state.join_hide_after, 1300);
        assert!(join_screen_open(&mut state, &input, 1299));
        assert!(!join_screen_open(&mut state, &input, 1300));
        assert!(state.join_screen_done);
        assert!(!join_screen_open(&mut state, &input, 2000));

        let dropped = netlost::Watch { lost_since: 0, dropped: true };
        let done_input = join_screen_open(&mut state, &open_input(&dropped), 3000);
        assert!(!done_input && state.join_screen_done);
        let mut fresh = JoinState::default();
        let mut dropped_input = open_input(&dropped);
        dropped_input.my_id = -1;
        assert!(!join_screen_open(&mut fresh, &dropped_input, 10));
        assert!(world_ready(true, false, true));
        assert!(!world_ready(false, false, true));
        assert!(!world_ready(true, true, true));
        assert!(!world_ready(true, false, false));
    }

    #[test]
    fn join_screen_view_builds_every_phase() {
        let cfg = JoinCfg { server: "Test:7788", player: "Alex", scripts: true };
        let refused = join_screen_view(&cfg, "server full", -1, "", &JoinProgress::default(), false, 0);
        assert_eq!(refused.phase, 5);
        assert_eq!(refused.headline, "CONNECTION REFUSED");
        assert_eq!(refused.detail, "server full");

        let fetching = join_screen_view(&cfg, "", -1, "", &JoinProgress::default(), false, 0);
        assert_eq!(fetching.phase, 0);
        assert_eq!(fetching.headline, "FETCHING SERVER");
        assert_eq!(fetching.detail, "Contacting the server and waiting for a slot...");
        assert!((fetching.progress - 0.13).abs() < 0.0001);
        assert_eq!(fetching.log, vec!["Connecting to Test:7788", "Sending handshake..."]);

        let connecting = join_screen_view(&cfg, "", -1, "Handshake 1", &JoinProgress::default(), false, 600);
        assert_eq!(connecting.phase, 1);
        assert_eq!(connecting.headline, "CONNECTING");
        assert_eq!(connecting.detail, "Handshake 1");
        assert!((connecting.progress - 0.23975).abs() < 0.0001);
        assert_eq!(connecting.log.last().unwrap(), "Handshake 1");

        let mut jp = JoinProgress { busy: true, resource_count: 4, file_count: 6, started_count: 0, current: "cars".to_string(), ..JoinProgress::default() };
        let downloading = join_screen_view(&cfg, "", 7, "", &jp, false, 0);
        assert_eq!(downloading.phase, 2);
        assert_eq!(downloading.headline, "DOWNLOADING RESOURCES");
        assert_eq!(downloading.detail, "cars");
        assert!((downloading.progress - (0.22 + 0.48 * (6.0 / 13.0))).abs() < 0.0001);
        assert_eq!(downloading.log, vec!["Requesting resources..."]);

        jp.started_count = 1;
        jp.current.clear();
        let loading = join_screen_view(&cfg, "", 7, "", &jp, false, 0);
        assert_eq!(loading.phase, 2);
        assert_eq!(loading.headline, "LOADING RESOURCES");
        assert_eq!(loading.detail, "6 files from 4 resources");
        assert!((loading.progress - (0.22 + 0.48 * (6.0 / 13.0) + 0.28 * 0.25)).abs() < 0.0001);

        jp.started_count = 4;
        let starting = join_screen_view(&cfg, "", 7, "", &jp, false, 0);
        assert_eq!(starting.phase, 3);
        assert_eq!(starting.headline, "STARTING RESOURCES");
        assert_eq!(starting.detail, "4 / 4 resources");
        assert!((starting.progress - (0.22 + 0.48 * (6.0 / 13.0) + 0.28)).abs() < 0.0001);

        let entering = join_screen_view(&cfg, "", 7, "", &JoinProgress::default(), false, 0);
        assert_eq!(entering.phase, 4);
        assert_eq!(entering.detail, "Loading map and assets...");
        assert_eq!(entering.progress, 0.88);
        let ready = join_screen_view(&cfg, "", 7, "", &JoinProgress::default(), true, 0);
        assert_eq!(ready.detail, "Almost there...");
        assert_eq!(ready.progress, 0.97);
        assert_eq!(ready.log, vec!["Handshake complete"]);

        let off = JoinCfg { server: "Test:7788", player: "Alex", scripts: false };
        let no_scripts = join_screen_view(&off, "", 7, "", &jp, true, 0);
        assert_eq!(no_scripts.phase, 4);
        assert_eq!(no_scripts.resource_count, 0);
    }

    #[test]
    fn lift_over_map_glides_with_key_and_vehicle_lift() {
        let mut host = Mock::new();
        let mut state = LiftState::default();
        let cfg = LiftCfg { map_key: 0x28, map_lift: 100, map_show_ms: 3000, map_lift_vehicle: true, map_lift_car: 250, unit: 1.0 };
        lift_over_map(&mut host, &mut state, &cfg, false, false, 1000);
        assert_eq!(state.bottom_lift, 0.0);

        host.keys.push(0x28);
        lift_over_map(&mut host, &mut state, &cfg, false, false, 2000);
        assert_eq!(state.map_until, 5000);
        assert!(host.events.contains(&"log hud: the minimap key, the badge and the chat go up for 3000 ms".to_string()));
        lift_over_map(&mut host, &mut state, &cfg, false, false, 2100);
        assert_eq!(state.map_until, 5100);
        assert!(state.bottom_lift > 0.0 && state.bottom_lift <= 250.0);

        host.keys.clear();
        host.in_vehicle = true;
        lift_over_map(&mut host, &mut state, &cfg, false, false, 2200);
        assert!(host.events.contains(&"log hud: in a vehicle: the badge and the chat go up over its minimap".to_string()));
        lift_over_map(&mut host, &mut state, &cfg, false, false, 2600);
        assert!(state.bottom_lift > 250.0 || (state.bottom_lift - 250.0).abs() <= 140.0);
        host.in_vehicle = false;
        lift_over_map(&mut host, &mut state, &cfg, false, false, 5000);
        assert!(host.events.contains(&"log hud: out of a vehicle: the badge and the chat come back down".to_string()));
        for t in (5100..=9000).step_by(100) {
            lift_over_map(&mut host, &mut state, &cfg, false, false, t);
        }
        assert_eq!(state.bottom_lift, 0.0);

        host.keys.push(0x28);
        lift_over_map(&mut host, &mut state, &cfg, true, false, 9100);
        assert_eq!(state.map_until, 5100);
        lift_over_map(&mut host, &mut state, &cfg, false, true, 9200);
        assert_eq!(state.map_until, 5100);
        host.game_in_front = false;
        lift_over_map(&mut host, &mut state, &cfg, false, false, 9300);
        assert_eq!(state.map_until, 5100);
    }

    #[test]
    fn badge_step_notices_versions_and_ui_visibility() {
        let mut host = Mock::new();
        let mut state = BadgeState::default();
        let mut lift = LiftState::default();
        let cfg = LiftCfg::default();
        let ui = Off::default();
        let mut input = BadgeInput {
            dropped: false,
            refused: "",
            my_id: -1,
            last_pong: 0,
            connecting: "Trying",
            server: "Test:7788",
            name: "Alex",
            ping: 25,
            server_ver: "",
            version: "0.4.2",
        };
        badge_step(&mut host, &mut state, &mut lift, &cfg, &ui, false, false, &input, 1000);
        assert_eq!(state.link, 0);
        assert_eq!(host.events.iter().filter(|e| e.starts_with("badge ")).count(), 1);
        assert!(host.events.iter().any(|e| e.starts_with("badge 0 Test:7788 Alex Trying 25 v0.4.2 false")));

        host.events.clear();
        input.my_id = 7;
        input.connecting = "";
        badge_step(&mut host, &mut state, &mut lift, &cfg, &ui, false, false, &input, 2000);
        assert_eq!(state.link, 1);
        assert_eq!(state.link_since, 2000);
        assert_eq!(host.events[0], format!("notify |Connected to Test:7788 {:#08X}", OK));
        assert!(host.events.contains(&"ask true".to_string()));
        badge_step(&mut host, &mut state, &mut lift, &cfg, &ui, false, false, &input, 3000);
        assert_eq!(host.events.iter().filter(|e| e == &"ask true").count(), 1);

        host.events.clear();
        input.last_pong = 3000;
        badge_step(&mut host, &mut state, &mut lift, &cfg, &ui, false, false, &input, 9500);
        assert_eq!(state.link, 2);
        assert_eq!(host.events[0], format!("notify |Lost the connection to the server {:#08X}", DANGER));

        host.events.clear();
        input.last_pong = 9900;
        input.server_ver = "0.5.0";
        badge_step(&mut host, &mut state, &mut lift, &cfg, &ui, false, false, &input, 10000);
        assert_eq!(state.link, 1);
        assert!(host.events.iter().any(|e| e.starts_with(&format!("badge 1 Test:7788 Alex  25 v0.4.2 \u{00b7} server v0.5.0 true"))));

        host.events.clear();
        input.dropped = true;
        badge_step(&mut host, &mut state, &mut lift, &cfg, &ui, false, false, &input, 11000);
        assert_eq!(state.link, 4);
        assert_eq!(host.events[0], format!("notify |Disconnected: the server stopped answering {:#08X}", DANGER));

        host.events.clear();
        input.dropped = false;
        input.refused = "server full";
        badge_step(&mut host, &mut state, &mut lift, &cfg, &ui, false, false, &input, 12000);
        assert_eq!(state.link, 3);
        assert!(host.events.iter().any(|e| e.starts_with("badge 3 Test:7788 Alex server full 25 ")));

        host.events.clear();
        let mut hidden = Off::default();
        hidden.part[serverui::Part::Badge.index()] = true;
        hidden.part[serverui::Part::Notices.index()] = true;
        input.refused = "";
        input.my_id = 7;
        input.last_pong = 12000;
        badge_step(&mut host, &mut state, &mut lift, &cfg, &hidden, false, false, &input, 12500);
        assert_eq!(state.link, 1);
        assert!(!host.events.iter().any(|e| e.starts_with("badge ")));
        assert!(!host.events.iter().any(|e| e.starts_with("notify ")));
        assert!(host.events.iter().any(|e| e == "log ui: Connected to Test:7788"));
    }

    #[test]
    fn fps_counter_chat_blob_parse_and_on_chat() {
        let mut fps = FpsCounter::default();
        fps.count_frame(100);
        assert_eq!(fps.since, 100);
        for t in 101..=1100 {
            fps.count_frame(t);
        }
        assert_eq!(fps.fps, 1001);
        assert_eq!(fps.since, 1100);
        assert_eq!(fps.frames, 0);
        for t in 1101..=2100 {
            fps.count_frame(t);
        }
        assert_eq!(fps.fps, 1000);
        assert_eq!(fps.since, 2100);
        assert_eq!(fps.frames, 0);

        assert_eq!(parse_chat_blob(&[]), None);
        assert_eq!(parse_chat_blob(&[1]), None);
        assert_eq!(parse_chat_blob(&[1, 0, 2, 0, b'a']), None);
        let mut blob = Vec::new();
        blob.extend_from_slice(&4u16.to_le_bytes());
        blob.extend_from_slice(&3u16.to_le_bytes());
        blob.extend_from_slice(b"Bob");
        blob.extend_from_slice(&5u16.to_le_bytes());
        blob.extend_from_slice(b"hello");
        assert_eq!(parse_chat_blob(&blob), Some((4, "Bob".to_string(), "hello".to_string())));
        let mut empty_name = Vec::new();
        empty_name.extend_from_slice(&0u16.to_le_bytes());
        empty_name.extend_from_slice(&0u16.to_le_bytes());
        empty_name.extend_from_slice(&5u16.to_le_bytes());
        empty_name.extend_from_slice(b"hello");
        assert_eq!(parse_chat_blob(&empty_name), Some((0, String::new(), "hello".to_string())));

        let theme = Theme::default();
        let mut host = Mock::new();
        host.chat.clear();
        on_chat_blob(&mut host, 7, true, &theme, &blob);
        assert_eq!(host.events.last().unwrap(), "log chat: Bob: hello");
        assert_eq!(host.chat, vec![("Bob".to_string(), "hello".to_string(), AQUA)]);

        let mut self_blob = Vec::new();
        self_blob.extend_from_slice(&7u16.to_le_bytes());
        self_blob.extend_from_slice(&4u16.to_le_bytes());
        self_blob.extend_from_slice(b"Alex");
        self_blob.extend_from_slice(&2u16.to_le_bytes());
        self_blob.extend_from_slice(b"hi");
        on_chat_blob(&mut host, 7, true, &theme, &self_blob);
        assert_eq!(host.chat.last().unwrap(), &("Alex".to_string(), "hi".to_string(), SUN));

        on_chat_blob(&mut host, 7, true, &theme, &empty_name);
        assert_eq!(host.chat.last().unwrap(), &(String::new(), "hello".to_string(), AQUA));
        assert_eq!(theme.name_colour(2), FLAMINGO);

        let before = host.chat.len();
        on_chat_blob(&mut host, 7, false, &theme, &blob);
        assert_eq!(host.chat.len(), before);
        assert_eq!(host.events.last().unwrap(), "log chat: Bob: hello");
        on_chat_blob(&mut host, 7, true, &theme, &[0, 0, 1]);
        assert_eq!(host.events.last().unwrap(), "log chat: Bob: hello");
    }
}
