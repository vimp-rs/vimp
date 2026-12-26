use std::collections::{BTreeMap, VecDeque};

use vimp_ui::hud::{
    self, Cam, HudRemote, ListInput, ListRow, Projection, TagInput, MIRROR_ID, PLAYER_KIND,
};
use vimp_ui::{
    key_by_name, key_ini_name, JoinScreenView, LostView, Notice, RowView, TagView, Theme,
    UiSettings,
};

use crate::netlost;
use crate::runtime::JoinProgress;
use crate::serverui::{Off, Part};
use crate::settings::atof_prefix;
use crate::ui_frame::{
    self, BadgeInput, BadgeState, FpsCounter, JoinCfg, JoinOpen, JoinState, LiftCfg, LiftState,
};

pub trait BootHost: ui_frame::Host {
    fn ini_string(&mut self, key: &str, default: &str) -> String;
    fn find_game_window(&mut self) -> Option<(i32, i32)>;
    fn kit_begin(&mut self, w: i32, h: i32, scale: f32, now: u64);
}

pub trait Host: ui_frame::Host {
    fn key_pressed(&mut self, vk: i32) -> bool;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn camera(&mut self) -> Cam;
    fn projection(&mut self) -> Projection;
    fn has_extra_tags(&self) -> bool;
    fn extra_tags(&mut self, me_pos: [f32; 3], cam: Cam, now: u64);
    fn tag(&mut self, view: &TagView);
    fn player_list(&mut self, rows: &[RowView], more: usize, title: &str, summary: &str, key: &str);
    fn notices(&mut self, list: &VecDeque<Notice>);
    fn block_game_input(&mut self);
    fn plain_warm(&mut self) -> u64;
    fn draw_chat(&mut self, now: u64);
    fn fps_badge(&mut self, fps: i32);
    fn lost_box(&mut self, view: &LostView);
    fn join_screen(&mut self, view: &JoinScreenView);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrepareState {
    pub loaded: bool,
    pub last_look: u64,
    pub has_game: bool,
    pub w: i32,
    pub h: i32,
}

impl Default for PrepareState {
    fn default() -> Self {
        PrepareState {
            loaded: false,
            last_look: 0,
            has_game: false,
            w: 1920,
            h: 1080,
        }
    }
}

fn atoi_prefix(text: &str) -> i32 {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut sign = 1i64;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        if bytes[i] == b'-' {
            sign = -1;
        }
        i += 1;
    }
    let mut value = 0i64;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        value = (value * 10 + i64::from(bytes[i] - b'0')).min(i64::from(i32::MAX) + 1);
        i += 1;
    }
    (sign * value).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

pub fn load_ui<H: BootHost>(host: &mut H, settings: &mut UiSettings) {
    let range = host.ini_string("tag_range", "150");
    settings.tag_range = atof_prefix(&range) as f32;
    let scale = host.ini_string("ui_scale", "1");
    settings.scale = atof_prefix(&scale) as f32;
    if settings.scale < 0.5 || settings.scale > 3.0 {
        settings.scale = 1.0;
    }
    let key = host.ini_string("players_key", "F3");
    let vk = key_by_name(&key);
    if vk != 0 {
        settings.list_key_vk = vk;
    }
    let name = key_ini_name(settings.list_key_vk);
    settings.list_key = name.clone();
    host.log(format!(
        "ui: list key {}, tag range {:.0} m, scale {:.2}",
        name, settings.tag_range, settings.scale
    ));
}

pub fn chat_load<H: BootHost>(host: &mut H, settings: &mut UiSettings, chat_key: &mut i32) {
    let k = host.ini_string("chat_key", "Enter");
    let vk = key_by_name(&k);
    if vk != 0 {
        *chat_key = vk;
    }
    let lines = atoi_prefix(&host.ini_string("chat_lines", "7"));
    let typing = atoi_prefix(&host.ini_string("chat_lines_typing", "12"));
    settings.chat_lines = lines.clamp(1, 30);
    settings.chat_lines_typing = typing.clamp(1, 40);
    host.log(format!(
        "ui: chat key {}, {} lines ({} typing)",
        k, settings.chat_lines, settings.chat_lines_typing
    ));
}

pub fn look_at_window<H: BootHost>(host: &mut H, state: &mut PrepareState, now: u64) {
    if now.wrapping_sub(state.last_look) < 2000 && state.has_game {
        return;
    }
    state.last_look = now;
    if let Some((w, h)) = host.find_game_window() {
        state.has_game = true;
        if w > 100 && h > 100 {
            state.w = w;
            state.h = h;
        }
    }
}

pub fn prepare_frame<H: BootHost>(
    host: &mut H,
    state: &mut PrepareState,
    settings: &mut UiSettings,
    chat_key: &mut i32,
    now: u64,
) {
    if !state.loaded {
        load_ui(host, settings);
        chat_load(host, settings, chat_key);
        state.loaded = true;
    }
    look_at_window(host, state, now);
    host.kit_begin(state.w, state.h, settings.scale, now);
}

#[derive(Debug, Clone)]
pub struct DrawState {
    pub list_shown: bool,
    pub max_health: i32,
    pub fps: FpsCounter,
    pub join: JoinState,
    pub lift: LiftState,
    pub badge: BadgeState,
    pub font_warm: bool,
    pub chat_closing_key: i32,
    pub chat_hold_frames: i32,
    pub typing: bool,
}

impl Default for DrawState {
    fn default() -> Self {
        DrawState {
            list_shown: true,
            max_health: 100,
            fps: FpsCounter::default(),
            join: JoinState::default(),
            lift: LiftState::default(),
            badge: BadgeState::default(),
            font_warm: false,
            chat_closing_key: 0,
            chat_hold_frames: 0,
            typing: false,
        }
    }
}

pub struct DrawCfg<'a> {
    pub settings: &'a UiSettings,
    pub theme: &'a Theme,
    pub srv_ui: &'a Off,
    pub my_id: i32,
    pub me: u64,
    pub me_valid: bool,
    pub me_name: &'a str,
    pub me_talking: bool,
    pub sent_health: Option<i32>,
    pub pause_hud: bool,
    pub tag_height: f32,
    pub roster: &'a BTreeMap<u16, String>,
    pub roster_on: bool,
    pub remotes: &'a [HudRemote],
    pub notices: &'a VecDeque<Notice>,
    pub fps_shown: bool,
    pub menu_open: bool,
    pub lost: &'a netlost::Watch,
    pub lost_dropped_at: u64,
    pub conn_lost_seconds: i32,
    pub loadscreen: bool,
    pub server: &'a str,
    pub refused: &'a str,
    pub connecting: &'a str,
    pub scripts: bool,
    pub join_busy: bool,
    pub join_progress: &'a JoinProgress,
    pub loading_screen_active: bool,
    pub screen_faded_in: bool,
    pub server_ver: &'a str,
    pub version: &'a str,
    pub ping: i32,
    pub last_pong: u64,
    pub lift_cfg: &'a LiftCfg,
}

impl DrawCfg<'_> {
    fn chat_on(&self) -> bool {
        !self.srv_ui.is_off(Part::Chat)
    }
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

pub fn draw<H: Host>(host: &mut H, state: &mut DrawState, cfg: &DrawCfg<'_>, now: u64) -> usize {
    if host.key_pressed(cfg.settings.list_key_vk) && !cfg.menu_open {
        state.list_shown = !state.list_shown;
    }
    if let Some(health) = cfg.sent_health {
        let low = (health & 0xFFFF) as u16 as i16;
        state.max_health = state.max_health.max(i32::from(low));
    }
    let me_pos = if cfg.me_valid {
        host.entity_coords(cfg.me)
    } else {
        [0.0; 3]
    };
    let mut in_range: Vec<ListRow> = Vec::new();
    for rm in cfg.remotes {
        if rm.kind != PLAYER_KIND || rm.id == MIRROR_ID {
            continue;
        }
        if rm.have_health {
            state.max_health = state.max_health.max(i32::from(rm.health));
        }
        let mut d = -1.0f32;
        if rm.spawned && cfg.me_valid {
            d = dist(rm.pos, me_pos);
        }
        in_range.push(ListRow {
            id: rm.id,
            name: rm.name.clone(),
            dist: d,
            near: true,
        });
    }
    let rows = hud::merge_rows(in_range, cfg.roster, cfg.my_id);
    let order = hud::tag_order(cfg.remotes, me_pos);
    let shown = hud::shown_count(&order);
    let tags_on = !cfg.srv_ui.is_off(Part::Tags) && !cfg.pause_hud;
    let extra = host.has_extra_tags();
    if (tags_on || (extra && !cfg.pause_hud)) && cfg.me_valid {
        let cam = host.camera();
        if extra && !cfg.pause_hud {
            host.extra_tags(me_pos, cam, now);
        }
        if tags_on {
            let projection = host.projection();
            let input = TagInput {
                now,
                me_pos,
                cam,
                projection,
                tag_range: cfg.settings.tag_range,
                tag_height: cfg.tag_height,
                max_health: state.max_health,
                theme: cfg.theme,
            };
            for id in &order {
                if let Some(rm) = cfg.remotes.iter().find(|r| r.id == *id) {
                    if let Some(view) = hud::tag_view(rm, &input) {
                        host.tag(&view);
                    }
                }
            }
        }
    }
    if !cfg.pause_hud {
        if state.list_shown && !cfg.srv_ui.is_off(Part::Players) {
            let input = ListInput {
                rows: &rows,
                remotes: cfg.remotes,
                now,
                me_valid: cfg.me_valid,
                my_id: cfg.my_id,
                me_name: cfg.me_name,
                me_talking: cfg.me_talking,
                sent_health: cfg.sent_health,
                max_health: state.max_health,
                roster_on: cfg.roster_on,
                roster_len: cfg.roster.len(),
                list_key_vk: cfg.settings.list_key_vk,
                theme: cfg.theme,
            };
            let out = hud::player_list_rows(&input);
            host.player_list(&out.rows, out.more, "PLAYERS", &out.summary, &out.key);
        }
        host.notices(cfg.notices);
    }
    let chat_on = cfg.chat_on();
    if state.typing {
        if !chat_on {
            state.typing = false;
        }
        if cfg.my_id < 0 || !cfg.me_valid {
            state.typing = false;
        } else {
            host.block_game_input();
        }
    } else if state.chat_closing_key != 0 || state.chat_hold_frames > 0 {
        host.block_game_input();
        if state.chat_closing_key != 0 && !host.key_down(state.chat_closing_key) {
            state.chat_closing_key = 0;
            state.chat_hold_frames = 6;
        }
        if state.chat_closing_key == 0 && state.chat_hold_frames > 0 {
            state.chat_hold_frames -= 1;
        }
    }
    if !state.font_warm && chat_on && cfg.my_id >= 0 {
        state.font_warm = true;
        let ms = host.plain_warm();
        host.log(format!("ui: chat font loaded ahead in {} ms", ms));
    }
    if !cfg.pause_hud {
        host.draw_chat(now);
    }
    state.fps.count_frame(now);
    if cfg.fps_shown {
        host.fps_badge(state.fps.fps);
    }
    if cfg.lost.lost_since != 0
        || (cfg.lost.dropped && now.wrapping_sub(cfg.lost_dropped_at) < netlost::DROPPED_SHOW_MS)
    {
        let count = (cfg.conn_lost_seconds as i64 as u64).wrapping_mul(1000);
        let view = LostView {
            server: cfg.server.to_string(),
            left: cfg.lost.left(now, count),
            frac: cfg.lost.frac(now, count),
            dropped: cfg.lost.dropped,
        };
        host.lost_box(&view);
    }
    let join_open = JoinOpen {
        me_valid: cfg.me_valid,
        my_id: cfg.my_id,
        lost: cfg.lost,
        refused: !cfg.refused.is_empty(),
        scripts: cfg.scripts,
        join_busy: cfg.join_busy,
        loading_screen_active: cfg.loading_screen_active,
        screen_faded_in: cfg.screen_faded_in,
    };
    if ui_frame::join_screen_open(&mut state.join, &join_open, now) {
        if !cfg.loadscreen {
            let ready = ui_frame::world_ready(
                cfg.me_valid,
                cfg.loading_screen_active,
                cfg.screen_faded_in,
            );
            let view = ui_frame::join_screen_view(
                &JoinCfg {
                    server: cfg.server,
                    player: cfg.me_name,
                    scripts: cfg.scripts,
                },
                cfg.refused,
                cfg.my_id,
                cfg.connecting,
                cfg.join_progress,
                ready,
                now,
            );
            host.join_screen(&view);
        }
    } else if !cfg.loadscreen && (!cfg.pause_hud || state.badge.link != 1) {
        let input = BadgeInput {
            dropped: cfg.lost.dropped,
            refused: cfg.refused,
            my_id: cfg.my_id,
            last_pong: cfg.last_pong,
            connecting: cfg.connecting,
            server: cfg.server,
            name: cfg.me_name,
            ping: cfg.ping,
            server_ver: cfg.server_ver,
            version: cfg.version,
        };
        ui_frame::badge_step(
            host,
            &mut state.badge,
            &mut state.lift,
            cfg.lift_cfg,
            cfg.srv_ui,
            state.typing,
            cfg.menu_open,
            &input,
            now,
        );
    } else {
        ui_frame::lift_over_map(
            host,
            &mut state.lift,
            cfg.lift_cfg,
            state.typing,
            cfg.menu_open,
            now,
        );
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        events: Vec<String>,
        ini: BTreeMap<String, String>,
        window: Option<(i32, i32)>,
        pressed: Vec<i32>,
        held: Vec<i32>,
        me_pos: [f32; 3],
        cam: Cam,
        projection: Projection,
        extra: bool,
        in_vehicle: bool,
        game_front: bool,
        plain_warm_ms: u64,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                events: Vec::new(),
                ini: BTreeMap::new(),
                window: None,
                pressed: Vec::new(),
                held: Vec::new(),
                me_pos: [0.0; 3],
                cam: Cam::default(),
                projection: Projection::default(),
                extra: false,
                in_vehicle: false,
                game_front: true,
                plain_warm_ms: 12,
            }
        }

        fn index(&self, needle: &str) -> usize {
            self.events
                .iter()
                .position(|e| e.contains(needle))
                .unwrap_or_else(|| panic!("missing event {needle} in {:?}", self.events))
        }
    }

    impl ui_frame::Host for Mock {
        fn game_in_front(&mut self) -> bool {
            self.game_front
        }
        fn key_down(&mut self, vk: i32) -> bool {
            self.held.contains(&vk)
        }
        fn ped_in_any_vehicle(&mut self) -> bool {
            self.in_vehicle
        }
        fn notify(&mut self, strong: &str, rest: &str, colour: u32) {
            self.events
                .push(format!("notify {}|{} {:#08X}", strong, rest, colour));
        }
        fn badge(&mut self, view: &vimp_ui::BadgeView) {
            self.events.push(format!(
                "badge {} {} {} {} {} {} {}",
                view.link, view.server, view.name, view.reason, view.ping, view.ver, view.ver_warn
            ));
        }
        fn ask_server_version(&mut self, version: bool) {
            self.events.push(format!("ask {}", version));
        }
        fn log(&mut self, line: String) {
            self.events.push(format!("log {}", line));
        }
    }

    impl Host for Mock {
        fn key_pressed(&mut self, vk: i32) -> bool {
            self.pressed.contains(&vk)
        }
        fn entity_coords(&mut self, _entity: u64) -> [f32; 3] {
            self.me_pos
        }
        fn camera(&mut self) -> Cam {
            self.cam
        }
        fn projection(&mut self) -> Projection {
            self.projection
        }
        fn has_extra_tags(&self) -> bool {
            self.extra
        }
        fn extra_tags(&mut self, me_pos: [f32; 3], cam: Cam, now: u64) {
            self.events.push(format!(
                "extra {:.1} {:.1} {:.1} {:.1} {}",
                me_pos[0], me_pos[1], me_pos[2], cam.fov, now
            ));
        }
        fn tag(&mut self, view: &TagView) {
            self.events.push(format!(
                "tag {} {} {:.1} {:.0} {:.0}",
                view.name, view.state, view.dist, view.sx, view.sy
            ));
        }
        fn player_list(&mut self, rows: &[RowView], more: usize, title: &str, summary: &str, key: &str) {
            self.events.push(format!(
                "player_list {} {} {} rows={} more={}",
                title,
                summary,
                key,
                rows.len(),
                more
            ));
        }
        fn notices(&mut self, list: &VecDeque<Notice>) {
            self.events.push(format!("notices {}", list.len()));
        }
        fn block_game_input(&mut self) {
            self.events.push("block".to_string());
        }
        fn plain_warm(&mut self) -> u64 {
            self.plain_warm_ms
        }
        fn draw_chat(&mut self, now: u64) {
            self.events.push(format!("draw_chat {}", now));
        }
        fn fps_badge(&mut self, fps: i32) {
            self.events.push(format!("fps_badge {}", fps));
        }
        fn lost_box(&mut self, view: &LostView) {
            self.events.push(format!(
                "lost_box {} {} {} {:.2}",
                view.server, view.left, view.frac, view.dropped
            ));
        }
        fn join_screen(&mut self, view: &JoinScreenView) {
            self.events.push(format!(
                "join_screen {} {} {} {} {:.2}",
                view.phase, view.headline, view.detail, view.server, view.progress
            ));
        }
    }

    impl BootHost for Mock {
        fn ini_string(&mut self, key: &str, default: &str) -> String {
            self.ini
                .get(key)
                .cloned()
                .unwrap_or_else(|| default.to_string())
        }
        fn find_game_window(&mut self) -> Option<(i32, i32)> {
            self.window
        }
        fn kit_begin(&mut self, w: i32, h: i32, scale: f32, now: u64) {
            self.events
                .push(format!("kit_begin {} {} {:.2} {}", w, h, scale, now));
        }
    }

    fn remote(id: u16, name: &str, pos: [f32; 3]) -> HudRemote {
        HudRemote {
            id,
            name: name.to_string(),
            pos,
            spawned: true,
            ..HudRemote::default()
        }
    }

    fn cfg<'a>(
        settings: &'a UiSettings,
        theme: &'a Theme,
        srv_ui: &'a Off,
        remotes: &'a [HudRemote],
        roster: &'a BTreeMap<u16, String>,
        progress: &'a JoinProgress,
        lift_cfg: &'a LiftCfg,
    ) -> DrawCfg<'a> {
        DrawCfg {
            settings,
            theme,
            srv_ui,
            my_id: 7,
            me: 100,
            me_valid: true,
            me_name: "Alex",
            me_talking: false,
            sent_health: None,
            pause_hud: false,
            tag_height: 1.0,
            roster,
            roster_on: true,
            remotes,
            notices: &EMPTY_NOTICES,
            fps_shown: false,
            menu_open: false,
            lost: &EMPTY_LOST,
            lost_dropped_at: 0,
            conn_lost_seconds: 15,
            loadscreen: false,
            server: "Test:7788",
            refused: "",
            connecting: "",
            scripts: false,
            join_busy: false,
            join_progress: progress,
            loading_screen_active: false,
            screen_faded_in: true,
            server_ver: "",
            version: "0.4.2",
            ping: 38,
            last_pong: 0,
            lift_cfg,
        }
    }

    static EMPTY_NOTICES: VecDeque<Notice> = VecDeque::new();
    static EMPTY_LOST: netlost::Watch = netlost::Watch { lost_since: 0, dropped: false };

    #[test]
    fn prepare_frame_loads_once_and_prepares_window() {
        let mut host = Mock::new();
        host.ini.insert("players_key".into(), "F5".into());
        host.ini.insert("tag_range".into(), "120".into());
        host.ini.insert("ui_scale".into(), "0.5".into());
        host.ini.insert("chat_key".into(), "T".into());
        host.ini.insert("chat_lines".into(), "9".into());
        host.ini.insert("chat_lines_typing".into(), "15".into());
        host.window = Some((1280, 720));
        let mut state = PrepareState::default();
        let mut settings = UiSettings::default();
        let mut chat_key = 0x0D;
        prepare_frame(&mut host, &mut state, &mut settings, &mut chat_key, 1000);
        assert_eq!(settings.tag_range, 120.0);
        assert_eq!(settings.scale, 0.5);
        assert_eq!(settings.list_key_vk, key_by_name("F5"));
        assert_eq!(settings.list_key, "F5");
        assert_eq!(settings.chat_lines, 9);
        assert_eq!(settings.chat_lines_typing, 15);
        assert_eq!(chat_key, key_by_name("T"));
        assert_eq!(state.w, 1280);
        assert_eq!(state.h, 720);
        assert_eq!(
            host.events,
            vec![
                "log ui: list key F5, tag range 120 m, scale 0.50".to_string(),
                "log ui: chat key T, 9 lines (15 typing)".to_string(),
                "kit_begin 1280 720 0.50 1000".to_string(),
            ]
        );

        host.events.clear();
        host.window = Some((1920, 1080));
        prepare_frame(&mut host, &mut state, &mut settings, &mut chat_key, 1500);
        assert_eq!(host.events, vec!["kit_begin 1280 720 0.50 1500".to_string()]);
        host.events.clear();
        prepare_frame(&mut host, &mut state, &mut settings, &mut chat_key, 3500);
        assert_eq!(
            host.events,
            vec!["kit_begin 1920 1080 0.50 3500".to_string()]
        );

        let mut odd = Mock::new();
        odd.ini.insert("ui_scale".into(), "4".into());
        odd.ini.insert("players_key".into(), "notakey".into());
        odd.ini.insert("chat_lines".into(), "99".into());
        odd.ini.insert("chat_lines_typing".into(), "0".into());
        odd.window = Some((50, 50));
        let mut state2 = PrepareState::default();
        let mut settings2 = UiSettings::default();
        let mut chat_key2 = 0x0D;
        prepare_frame(&mut odd, &mut state2, &mut settings2, &mut chat_key2, 10);
        assert_eq!(settings2.scale, 1.0);
        assert_eq!(settings2.list_key_vk, key_by_name("F3"));
        assert_eq!(settings2.chat_lines, 30);
        assert_eq!(settings2.chat_lines_typing, 1);
        assert_eq!(state2.w, 1920);
        assert_eq!(state2.h, 1080);
        assert!(state2.has_game);
    }

    #[test]
    fn draw_orders_tags_list_notices_chat_fps_and_returns_shown() {
        let mut host = Mock::new();
        let mut settings = UiSettings::default();
        settings.tag_range = 150.0;
        let theme = Theme::default();
        let ui = Off::default();
        let mut bob = remote(2, "Bob", [10.0, 0.0, 0.0]);
        bob.have_health = true;
        bob.health = 80;
        bob.aiming = true;
        let far = HudRemote {
            id: 3,
            name: "Far".to_string(),
            kind: 2,
            spawned: false,
            ..HudRemote::default()
        };
        let mut mirror = remote(MIRROR_ID, "Mirror", [5.0, 0.0, 0.0]);
        mirror.kind = PLAYER_KIND;
        let remotes = vec![bob, far, mirror];
        let mut roster = BTreeMap::new();
        roster.insert(3u16, "Far".to_string());
        roster.insert(9u16, "Nine".to_string());
        let progress = JoinProgress::default();
        let lift_cfg = LiftCfg::default();
        host.cam = Cam {
            pos: [0.0; 3],
            rot: [0.0, 0.0, -1.5707964],
            fov: 50.0,
        };
        let notices = VecDeque::new();
        let lost = netlost::Watch::default();
        let mut c = cfg(&settings, &theme, &ui, &remotes, &roster, &progress, &lift_cfg);
        c.notices = &notices;
        c.lost = &lost;
        c.sent_health = Some(120 | (1 << 16));
        c.fps_shown = true;
        let mut state = DrawState::default();
        state.join.join_screen_done = true;
        let shown = draw(&mut host, &mut state, &c, 1000);
        assert_eq!(state.max_health, 120);
        assert_eq!(shown, 1);
        assert!(host.index("tag Bob aiming 10.0") < host.index("tag Mirror "));
        assert!(host.index("tag Bob") < host.index("notices 0"));
        assert!(host.index("tag Bob") < host.index("draw_chat 1000"));
        let list_at = host.index("player_list PLAYERS 2 online \u{00b7} 1 near F3 rows=4 more=0");
        assert!(list_at < host.index("notices 0"));
        assert_eq!(
            host.events
                .iter()
                .filter(|e| e.starts_with("log ui: chat font loaded ahead in 12 ms"))
                .count(),
            1
        );
        assert!(host.index("log ui: chat font loaded ahead") < host.index("draw_chat 1000"));
        assert!(host.index("draw_chat 1000") < host.index("fps_badge "));
        assert!(!host.events.iter().any(|e| e.starts_with("lost_box")));
        assert!(!host.events.iter().any(|e| e.starts_with("join_screen")));
        assert!(host.events.iter().any(|e| e.starts_with("badge 1 Test:7788 Alex")));
        assert_eq!(state.badge.link, 1);
        assert_eq!(state.badge.link_since, 1000);
        assert!(host.events.contains(&"ask true".to_string()));

        host.events.clear();
        state.max_health = 100;
        let mut bigger = remote(4, "Huge", [12.0, 0.0, 0.0]);
        bigger.have_health = true;
        bigger.health = 200;
        let remotes2 = vec![bigger];
        let mut c2 = cfg(&settings, &theme, &ui, &remotes2, &roster, &progress, &lift_cfg);
        c2.notices = &notices;
        c2.lost = &lost;
        c2.me_valid = false;
        draw(&mut host, &mut state, &c2, 2000);
        assert_eq!(state.max_health, 200);
        assert!(!host.events.iter().any(|e| e.starts_with("tag ")));
        assert!(!host.events.iter().any(|e| e.starts_with("extra ")));
        assert!(host.events.iter().any(|e| e.starts_with("player_list PLAYERS 2 online")));
    }

    #[test]
    fn draw_extra_tags_and_serverui_gating() {
        let mut host = Mock::new();
        let settings = UiSettings::default();
        let theme = Theme::default();
        let mut ui = Off::default();
        ui.part[Part::Tags.index()] = true;
        ui.part[Part::Players.index()] = true;
        let remotes = vec![remote(2, "Bob", [10.0, 0.0, 0.0])];
        let roster = BTreeMap::new();
        let progress = JoinProgress::default();
        let lift_cfg = LiftCfg::default();
        let notices = VecDeque::new();
        let lost = netlost::Watch::default();
        host.extra = true;
        host.cam = Cam {
            pos: [0.0; 3],
            rot: [0.0, 0.0, -1.5707964],
            fov: 55.0,
        };
        let mut c = cfg(&settings, &theme, &ui, &remotes, &roster, &progress, &lift_cfg);
        c.notices = &notices;
        c.lost = &lost;
        let mut state = DrawState::default();
        let shown = draw(&mut host, &mut state, &c, 1000);
        assert_eq!(shown, 1);
        assert!(host.events.iter().any(|e| e == "extra 0.0 0.0 0.0 55.0 1000"));
        assert!(!host.events.iter().any(|e| e.starts_with("tag ")));
        assert!(!host.events.iter().any(|e| e.starts_with("player_list")));
        assert!(host.events.iter().any(|e| e == "notices 0"));
    }

    #[test]
    fn draw_typing_closing_hold_and_font_warm_rules() {
        let mut host = Mock::new();
        let settings = UiSettings::default();
        let theme = Theme::default();
        let ui = Off::default();
        let remotes: Vec<HudRemote> = Vec::new();
        let roster = BTreeMap::new();
        let progress = JoinProgress::default();
        let lift_cfg = LiftCfg::default();
        let notices = VecDeque::new();
        let lost = netlost::Watch::default();
        let mut c = cfg(&settings, &theme, &ui, &remotes, &roster, &progress, &lift_cfg);
        c.notices = &notices;
        c.lost = &lost;

        let mut state = DrawState::default();
        state.typing = true;
        draw(&mut host, &mut state, &c, 1000);
        assert!(state.typing);
        assert!(host.events.contains(&"block".to_string()));
        assert!(state.font_warm);
        assert_eq!(
            host.events
                .iter()
                .filter(|e| e.starts_with("log ui: chat font loaded ahead"))
                .count(),
            1
        );

        host.events.clear();
        state.typing = false;
        state.chat_closing_key = 0x0D;
        host.held.clear();
        draw(&mut host, &mut state, &c, 2000);
        assert_eq!(state.chat_closing_key, 0);
        assert_eq!(state.chat_hold_frames, 5);
        assert!(host.events.contains(&"block".to_string()));
        for _ in 0..5 {
            host.events.clear();
            draw(&mut host, &mut state, &c, 3000);
            assert!(host.events.contains(&"block".to_string()));
        }
        assert_eq!(state.chat_hold_frames, 0);
        host.events.clear();
        draw(&mut host, &mut state, &c, 4000);
        assert!(!host.events.contains(&"block".to_string()));

        let mut ui_chat_off = Off::default();
        ui_chat_off.part[Part::Chat.index()] = true;
        let mut c_off = cfg(&settings, &theme, &ui_chat_off, &remotes, &roster, &progress, &lift_cfg);
        c_off.notices = &notices;
        c_off.lost = &lost;
        let mut state2 = DrawState::default();
        state2.typing = true;
        host.events.clear();
        draw(&mut host, &mut state2, &c_off, 5000);
        assert!(!state2.typing);
        assert!(host.events.contains(&"block".to_string()));
        assert!(!state2.font_warm);

        let mut c_idle = cfg(&settings, &theme, &ui_chat_off, &remotes, &roster, &progress, &lift_cfg);
        c_idle.notices = &notices;
        c_idle.lost = &lost;
        c_idle.my_id = -1;
        let mut state3 = DrawState::default();
        state3.typing = true;
        host.events.clear();
        draw(&mut host, &mut state3, &c_idle, 6000);
        assert!(!state3.typing);
        assert!(!host.events.contains(&"block".to_string()));

        let mut c_not_typing = cfg(&settings, &theme, &ui, &remotes, &roster, &progress, &lift_cfg);
        c_not_typing.notices = &notices;
        c_not_typing.lost = &lost;
        let mut state4 = DrawState::default();
        host.events.clear();
        draw(&mut host, &mut state4, &c_not_typing, 7000);
        assert!(state4.font_warm);
    }

    #[test]
    fn draw_list_key_toggle_and_menu_gate() {
        let mut host = Mock::new();
        let settings = UiSettings::default();
        let theme = Theme::default();
        let ui = Off::default();
        let remotes: Vec<HudRemote> = Vec::new();
        let roster = BTreeMap::new();
        let progress = JoinProgress::default();
        let lift_cfg = LiftCfg::default();
        let notices = VecDeque::new();
        let lost = netlost::Watch::default();
        host.pressed.push(settings.list_key_vk);
        let mut c = cfg(&settings, &theme, &ui, &remotes, &roster, &progress, &lift_cfg);
        c.notices = &notices;
        c.lost = &lost;
        let mut state = DrawState::default();
        draw(&mut host, &mut state, &c, 100);
        assert!(!state.list_shown);
        assert!(!host.events.iter().any(|e| e.starts_with("player_list")));
        host.events.clear();
        host.pressed.clear();
        draw(&mut host, &mut state, &c, 200);
        assert!(!state.list_shown);

        let mut c_menu = cfg(&settings, &theme, &ui, &remotes, &roster, &progress, &lift_cfg);
        c_menu.notices = &notices;
        c_menu.lost = &lost;
        c_menu.menu_open = true;
        host.pressed.clear();
        host.pressed.push(settings.list_key_vk);
        state.list_shown = false;
        draw(&mut host, &mut state, &c_menu, 300);
        assert!(!state.list_shown);
        assert!(!host.events.iter().any(|e| e.starts_with("player_list")));
        state.list_shown = true;
        draw(&mut host, &mut state, &c_menu, 400);
        assert!(host.events.iter().any(|e| e.starts_with("player_list PLAYERS")));
    }

    #[test]
    fn draw_pause_hud_skips_world_hud_but_keeps_bridge_and_lost_box() {
        let mut host = Mock::new();
        let settings = UiSettings::default();
        let theme = Theme::default();
        let ui = Off::default();
        let remotes = vec![remote(2, "Bob", [10.0, 0.0, 0.0])];
        let roster = BTreeMap::new();
        let progress = JoinProgress::default();
        let lift_cfg = LiftCfg::default();
        let notices = VecDeque::new();
        let lost = netlost::Watch {
            lost_since: 9000,
            dropped: false,
        };
        let mut c = cfg(&settings, &theme, &ui, &remotes, &roster, &progress, &lift_cfg);
        c.notices = &notices;
        c.lost = &lost;
        c.pause_hud = true;
        c.my_id = -1;
        c.loadscreen = true;
        let mut state = DrawState::default();
        draw(&mut host, &mut state, &c, 10_000);
        assert!(!host.events.iter().any(|e| e.starts_with("tag ")));
        assert!(!host.events.iter().any(|e| e.starts_with("player_list")));
        assert!(!host.events.iter().any(|e| e.starts_with("notices")));
        assert!(!host.events.iter().any(|e| e.starts_with("draw_chat")));
        let expect_left = lost.left(10_000, 15_000);
        let expect_frac = lost.frac(10_000, 15_000);
        let event = format!(
            "lost_box Test:7788 {} {} {:.2}",
            expect_left, expect_frac, false
        );
        assert!(host.events.contains(&event), "{:?} missing {}", host.events, event);
        assert!(!host.events.iter().any(|e| e.starts_with("badge ")));
        assert!(!host.events.iter().any(|e| e.starts_with("join_screen")));

        host.events.clear();
        state.badge.link = 0;
        c.my_id = 7;
        c.loadscreen = false;
        old_pause_draw_probe(&mut host, &mut state, &c, 11_000);
        assert!(host.events.iter().any(|e| e.starts_with("badge 1 Test:7788")));

        host.events.clear();
        draw(&mut host, &mut state, &c, 12_000);
        assert_eq!(state.badge.link, 1);
        assert!(!host.events.iter().any(|e| e.starts_with("badge ")));
        assert!(!host.events.iter().any(|e| e.starts_with("notify")));
    }

    fn old_pause_draw_probe<H: Host>(host: &mut H, state: &mut DrawState, cfg: &DrawCfg<'_>, now: u64) {
        draw(host, state, cfg, now);
    }

    #[test]
    fn draw_join_screen_phase_and_loadscreen_gate() {
        let mut host = Mock::new();
        let settings = UiSettings::default();
        let theme = Theme::default();
        let ui = Off::default();
        let remotes: Vec<HudRemote> = Vec::new();
        let roster = BTreeMap::new();
        let mut progress = JoinProgress {
            busy: true,
            resource_count: 2,
            file_count: 3,
            started_count: 1,
            current: "cars".to_string(),
            ..JoinProgress::default()
        };
        let lift_cfg = LiftCfg::default();
        let notices = VecDeque::new();
        let lost = netlost::Watch::default();
        let mut c = cfg(&settings, &theme, &ui, &remotes, &roster, &progress, &lift_cfg);
        c.notices = &notices;
        c.lost = &lost;
        c.scripts = true;
        c.join_busy = true;
        let mut state = DrawState::default();
        draw(&mut host, &mut state, &c, 1000);
        assert!(host.events.iter().any(|e| e.starts_with("join_screen 2 LOADING RESOURCES cars Test:7788 0.57")));
        assert!(!host.events.iter().any(|e| e.starts_with("badge ")));

        host.events.clear();
        c.loadscreen = true;
        state.join = JoinState::default();
        draw(&mut host, &mut state, &c, 2000);
        assert!(!host.events.iter().any(|e| e.starts_with("join_screen")));
        assert!(!host.events.iter().any(|e| e.starts_with("badge ")));

        host.events.clear();
        progress = JoinProgress::default();
        let mut c2 = cfg(&settings, &theme, &ui, &remotes, &roster, &progress, &lift_cfg);
        c2.notices = &notices;
        c2.lost = &lost;
        c2.my_id = -1;
        c2.connecting = "Trying";
        state.join = JoinState::default();
        draw(&mut host, &mut state, &c2, 3000);
        assert!(host.events.iter().any(|e| e.starts_with("join_screen 1 CONNECTING Trying Test:7788")));
    }
}
