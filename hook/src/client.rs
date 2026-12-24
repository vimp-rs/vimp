use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use vimp_client::lobby::{PressOutcome, REFRESH_ERROR_NO_START};
use vimp_client::menu::{Menu, MenuDevice, MenuEvent};
use vimp_client::settings::SERVERS_PAGE;
use vimp_client::voice::Mode;
use vimp_client::{
    ChatContext, ChatController, ChatEvent, ChatKey, ChatMods, ClientLink, Clipboard, ConnectionState, Host,
    HostAction, HostEnv, JoinProgress, Lobby, Part, Protocol, ResourceSettings, RuntimeConfig, RuntimeEvent, Tone,
};
use vimp_present::Console;
use vimp_ui::{
    key_by_name, key_ini_name, merge_rows, row_distance, Cam, HudRemote, JoinScreenView, ListRow, Metrics,
    Projection, TagView, Theme, UiState,
};

pub const VERSION: &str = "0.3.8-beta.2";

#[derive(Clone, Debug)]
pub struct HudFrame {
    pub me_valid: bool,
    pub me_pos: [f32; 3],
    pub cam: Cam,
    pub projection: Projection,
    pub me_talking: bool,
    pub remotes: Vec<HudRemote>,
    pub rows: Vec<ListRow>,
    pub extra_tags: Vec<TagView>,
}

impl Default for HudFrame {
    fn default() -> Self {
        HudFrame {
            me_valid: false,
            me_pos: [0.0; 3],
            cam: Cam::default(),
            projection: Projection::default(),
            me_talking: false,
            remotes: Vec::new(),
            rows: Vec::new(),
            extra_tags: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShellOutcome {
    pub quit: bool,
    pub refresh_server_info: bool,
}

pub fn merge_outcome(into: &mut ShellOutcome, other: ShellOutcome) {
    into.quit |= other.quit;
    into.refresh_server_info |= other.refresh_server_info;
}

pub fn tone_colour(tone: Tone, theme: &Theme) -> u32 {
    match tone {
        Tone::Aqua => theme.aqua,
        Tone::Sunset => theme.sunset,
        Tone::Mist => theme.mist,
        Tone::Warn => theme.warn,
        Tone::Danger => theme.danger,
        Tone::Sun => theme.sun,
        Tone::Ok => theme.ok,
    }
}

pub fn refusal_text(reason: &str, detail: Option<&str>) -> String {
    match detail {
        Some(text) if !text.is_empty() => text.to_string(),
        _ => reason.to_string(),
    }
}

pub fn link_notice(link: i32, server: &str) -> Option<String> {
    match link {
        1 => Some(format!("Connected to {server}")),
        2 => Some("Lost the connection to the server".to_string()),
        3 => Some("The server refused the connection".to_string()),
        4 => Some("Disconnected: the server stopped answering".to_string()),
        _ => None,
    }
}

pub fn chat_vk(vk: u32) -> Option<ChatKey> {
    Some(match vk {
        0x08 => ChatKey::Backspace,
        0x09 => ChatKey::Tab,
        0x0D => ChatKey::Enter,
        0x1B => ChatKey::Escape,
        0x21 => ChatKey::PageUp,
        0x22 => ChatKey::PageDown,
        0x23 => ChatKey::End,
        0x24 => ChatKey::Home,
        0x25 => ChatKey::Left,
        0x26 => ChatKey::Up,
        0x27 => ChatKey::Right,
        0x28 => ChatKey::Down,
        0x2D => ChatKey::Insert,
        0x2E => ChatKey::Delete,
        _ => return None,
    })
}

#[cfg(windows)]
pub struct SystemClipboard;

#[cfg(windows)]
impl Clipboard for SystemClipboard {
    fn get(&mut self) -> String {
        vimp_present::clipboard_text()
    }

    fn set(&mut self, text: &str) -> bool {
        vimp_present::set_clipboard_text(text)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuEffects {
    pub test_sound: bool,
    pub hear_self: Option<bool>,
}

pub struct ClientShell {
    pub link: ClientLink,
    pub host: Host,
    pub console: Console,
    pub chat: ChatController,
    pub ui: UiState,
    pub hud: HudFrame,
    pub server: String,
    pub link_reason: String,
    pub join_progress: JoinProgress,
    pub world_ready: bool,
    pub pause_menu: bool,
    pub lobby: Lobby,
    pub menu: Menu,
    pub resources: ResourceSettings,
    pub ini_path: Option<PathBuf>,
    pub hook_dir: PathBuf,
    pub console_key_vk: u32,
    pub console_enabled: bool,
    pub refresh_rx: Option<Receiver<crate::lobby_os::RefreshDone>>,
    pub start_rx: Option<Receiver<crate::lobby_os::StartDone>>,
    pub start_addr: Option<String>,
    pub switch_process: Option<usize>,
    join_done: bool,
    join_hide_after: u64,
    join_open: bool,
    clipboard: Box<dyn Clipboard + Send>,
    pending_logs: Vec<String>,
    last_net_error: Option<String>,
}

impl ClientShell {
    pub fn offline(
        config: RuntimeConfig,
        metrics: Box<dyn Metrics + Send + Sync>,
        clipboard: Box<dyn Clipboard + Send>,
    ) -> Self {
        ClientShell::with_link(ClientLink::offline(config), String::new(), metrics, clipboard)
    }

    pub fn open(
        server: &str,
        config: RuntimeConfig,
        metrics: Box<dyn Metrics + Send + Sync>,
        clipboard: Box<dyn Clipboard + Send>,
    ) -> std::io::Result<Self> {
        let link = ClientLink::open(server, config)?;
        let label = server.trim();
        let label = if label.is_empty() {
            link.peer().map(|p| p.to_string()).unwrap_or_default()
        } else {
            label.to_string()
        };
        Ok(ClientShell::with_link(link, label, metrics, clipboard))
    }

    pub fn with_link(
        link: ClientLink,
        server: String,
        metrics: Box<dyn Metrics + Send + Sync>,
        clipboard: Box<dyn Clipboard + Send>,
    ) -> Self {
        let label = if server.is_empty() {
            link.peer().map(|p| p.to_string()).unwrap_or_default()
        } else {
            server
        };
        let link = link;
        let lobby = Lobby::new(&label);
        ClientShell {
            link,
            host: Host::new(),
            console: Console::new(),
            chat: ChatController::new(),
            ui: UiState::with_metrics(metrics),
            hud: HudFrame::default(),
            server: label,
            link_reason: String::new(),
            join_progress: JoinProgress::default(),
            world_ready: true,
            pause_menu: false,
            lobby,
            menu: Menu::new(None),
            resources: ResourceSettings::new(),
            ini_path: None,
            hook_dir: PathBuf::new(),
            console_key_vk: 0x77,
            console_enabled: true,
            refresh_rx: None,
            start_rx: None,
            start_addr: None,
            switch_process: None,
            join_done: false,
            join_hide_after: 0,
            join_open: false,
            clipboard,
            pending_logs: Vec::new(),
            last_net_error: None,
        }
    }

    pub fn take_logs(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending_logs)
    }

    pub fn apply_actions(&mut self, actions: Vec<HostAction>, now: u64) -> ShellOutcome {
        self.ui.now = now;
        let mut outcome = ShellOutcome::default();
        for action in actions {
            match action {
                HostAction::ConsoleReply(text) => self.console.output(&text),
                HostAction::ConsoleWarn(text) => self.console.warning(&text),
                HostAction::Log(text) => self.pending_logs.push(text),
                HostAction::ChatNote { tag, text, tone } => {
                    let colour = tone_colour(tone, &self.ui.theme);
                    self.ui.chat_note(tag, text, colour);
                }
                HostAction::ChatClear => self.ui.chat.clear(),
                HostAction::ConsoleClear => self.console.clear(),
                HostAction::ConsoleFilter(rest) => self.console.set_filter(&rest),
                HostAction::RefreshServerInfo => outcome.refresh_server_info = true,
                HostAction::Quit => outcome.quit = true,
            }
        }
        outcome
    }

    fn refresh_names(&mut self, env: &dyn HostEnv) {
        let names = self.host.all_names(self.link.runtime(), env);
        self.console.set_extra_names(&names);
    }

    fn sync_settings(&mut self) {
        let tag_height = self.link.runtime().config.tag_height;
        let list_key_vk = self.link.runtime().config.list_key_vk;
        let settings = &self.host.settings;
        self.ui.settings.tag_range = settings.tag_range;
        self.ui.settings.scale = settings.ui_scale;
        self.ui.settings.tag_height = tag_height;
        self.ui.settings.list_key_vk = list_key_vk;
        self.ui.settings.list_key = key_ini_name(list_key_vk);
        self.ui.settings.validate();
    }

    pub fn handle_list_key(&mut self, vk: u32, env: &dyn HostEnv) -> bool {
        if vk == self.ui.settings.list_key_vk as u32 && !env.menu_open() && !self.menu.active() {
            self.ui.toggle_player_list();
            true
        } else {
            false
        }
    }

    fn update_hud_state(&mut self, env: &dyn HostEnv) {
        let loadscreen = env.loadscreen();
        let menu_open = env.menu_open();
        self.pause_menu = menu_open;
        self.ui.loadscreen = loadscreen;
        self.ui.pause_hud = loadscreen || (self.link.runtime().config.pause_hide_hud && menu_open);
    }

    pub fn sync_menu_settings(&mut self) {
        let previous_debug = self.host.settings.debug;
        let debug = self.menu.bool_value("debug");
        self.host.settings.debug = debug;
        if debug && !previous_debug {
            self.host.debug_panel = true;
        }
        if let Some(value) = self.menu.f32_value("tag_range") {
            self.host.settings.tag_range = value;
        }
        if let Some(value) = self.menu.f32_value("ui_scale") {
            self.host.settings.ui_scale = value;
        }
        if let Ok(value) = self.menu.value("chat_lines").parse::<i32>() {
            self.ui.settings.chat_lines = value.clamp(1, 30);
        }
        if let Ok(value) = self.menu.value("chat_lines_typing").parse::<i32>() {
            self.ui.settings.chat_lines_typing = value.clamp(1, 40);
        }
        let config = &mut self.link.runtime_mut().config;
        let players_key = key_by_name(self.menu.value("players_key"));
        if players_key != 0 {
            config.list_key_vk = players_key;
        }
        let voice_key = key_by_name(self.menu.value("voice_key"));
        if voice_key != 0 {
            config.voice_key_vk = voice_key;
        }
        config.voice = self.menu.bool_value("voice");
        config.voice_mode = Mode::parse(self.menu.value("voice_mode"));
        if let Some(value) = self.menu.f32_value("voice_volume") {
            config.voice_volume = value;
        }
        if let Some(value) = self.menu.f32_value("mic_gain") {
            config.mic_gain = value;
        }
        config.voice_input_device = self.menu.value("voice_input_device").to_string();
        config.voice_output_device = self.menu.value("voice_output_device").to_string();
        if let Ok(value) = self.menu.value("conn_lost_after").trim().parse::<i64>() {
            config.conn_lost_after_ms = value.clamp(0, 60) as u64 * 1000;
        }
        if let Ok(value) = self.menu.value("conn_lost_countdown").trim().parse::<i64>() {
            config.conn_lost_countdown_ms = value.clamp(1, 300) as u64 * 1000;
        }
    }

    pub fn refresh_menu_devices(&mut self) {
        let input: Vec<MenuDevice> = vimp_client::voice::devices(true)
            .into_iter()
            .map(|d| MenuDevice {
                id: d.id,
                name: d.name,
                is_default: d.is_default,
            })
            .collect();
        let output: Vec<MenuDevice> = vimp_client::voice::devices(false)
            .into_iter()
            .map(|d| MenuDevice {
                id: d.id,
                name: d.name,
                is_default: d.is_default,
            })
            .collect();
        self.menu.refresh_devices(&input, &output);
    }

    pub fn open_menu(&mut self, page: u8, now: u64) {
        self.menu.open(page, now, &mut self.lobby);
        self.refresh_menu_devices();
    }

    pub fn spawn_refresh(&mut self) {
        if self.refresh_rx.is_some() {
            return;
        }
        let ini = self.ini_path.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let done = crate::lobby_os::refresh_worker(ini);
            let _ = tx.send(done);
        });
        self.refresh_rx = Some(rx);
    }

    pub fn begin_start(&mut self, addr: &str) -> bool {
        let Some(host) = crate::lobby_os::host_exe(self.ini_path.as_deref()) else {
            let colour = self.ui.theme.danger;
            self.ui.notice("Servers", "vimp.exe was not found", colour);
            return false;
        };
        let host = host.to_string_lossy().into_owned();
        self.lobby.starting = true;
        self.start_addr = Some(addr.to_string());
        let layer = crate::lobby_os::layer_exe();
        let log_path = self.hook_dir.join("vimp-switch.log").to_string_lossy().into_owned();
        let addr_owned = addr.to_string();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let done = crate::lobby_os::start_worker(host, addr_owned, layer, log_path);
            let _ = tx.send(done);
        });
        self.start_rx = Some(rx);
        true
    }

    pub fn poll_workers(&mut self, now: u64) {
        let refresh = match &self.refresh_rx {
            Some(rx) => match rx.try_recv() {
                Ok(done) => Some(Ok(done)),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err(())),
            },
            None => None,
        };
        if let Some(result) = refresh {
            self.refresh_rx = None;
            let (list, error) = match result {
                Ok(done) => (done.list, done.error),
                Err(()) => (Vec::new(), REFRESH_ERROR_NO_START.to_string()),
            };
            let line = self.lobby.finish_refresh(list, error, now);
            self.pending_logs.push(line);
        }
        let start = match &self.start_rx {
            Some(rx) => match rx.try_recv() {
                Ok(done) => Some(Ok(done)),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err(())),
            },
            None => None,
        };
        if let Some(result) = start {
            self.start_rx = None;
            let addr = self.start_addr.take().unwrap_or_default();
            match result {
                Ok(done) => {
                    if let Some(handle) = done.process {
                        let line = self.lobby.start_detached_result(&done.addr, true);
                        self.pending_logs.push(line);
                        self.lobby.starting = false;
                        self.switch_process = Some(handle);
                        self.lobby.quit_at = now.saturating_add(1500);
                    } else {
                        self.lobby.starting = false;
                        self.pending_logs.push(format!(
                            "lobby: cannot start the game on {}: {}",
                            done.addr, done.why
                        ));
                        self.lobby.fail = done.why;
                    }
                }
                Err(()) => {
                    self.lobby.starting = false;
                    let why = REFRESH_ERROR_NO_START.to_string();
                    self.pending_logs.push(format!("lobby: cannot start the game on {addr}: {why}"));
                    self.lobby.fail = why;
                }
            }
        }
    }

    pub fn handle_menu_events(&mut self) -> MenuEffects {
        let mut effects = MenuEffects::default();
        for event in self.menu.take_events() {
            match event {
                MenuEvent::Log(line) => self.pending_logs.push(line),
                MenuEvent::Notice { tag, text } => {
                    let colour = self.ui.theme.aqua;
                    self.ui.notice(tag, text, colour);
                }
                MenuEvent::RefreshLobby => self.spawn_refresh(),
                MenuEvent::PressServer { outcome, .. } => match outcome {
                    PressOutcome::AlreadyHere => {
                        let colour = self.ui.theme.aqua;
                        self.ui.notice("Servers", "You are on this server", colour);
                    }
                    PressOutcome::Password(text) => {
                        let colour = self.ui.theme.warn;
                        self.ui.notice("Servers", text, colour);
                    }
                    PressOutcome::Armed | PressOutcome::Busy => {}
                    PressOutcome::Start { addr, .. } => {
                        self.begin_start(&addr);
                    }
                },
                MenuEvent::TestSound => effects.test_sound = true,
                MenuEvent::HearSelf(value) => effects.hear_self = Some(value),
            }
        }
        effects
    }

    pub fn handle_quit_due(&mut self) {
        let handle = self.switch_process.take().unwrap_or(0);
        let state = if handle != 0 {
            crate::lobby_os::wait_process(handle, 0)
        } else {
            u32::MAX
        };
        if state == crate::lobby_os::WAIT_TIMEOUT_VALUE {
            crate::lobby_os::close_process(handle);
            crate::logf!("lobby: the game closes for the server picked");
            crate::lobby_os::mark_switch_intent(&self.hook_dir.join("ViceHook.log"));
            if let Err(error) = crate::lobby_os::terminate_self() {
                crate::logf!(
                    "lobby: server-switch close failed (Windows error {error}); see vimp-switch.log"
                );
                let colour = self.ui.theme.danger;
                self.ui
                    .notice("Servers", "Could not close this game. See vimp-switch.log.", colour);
            }
        } else {
            let mut logged = false;
            if state == crate::lobby_os::WAIT_EXITED_VALUE {
                if let Some(code) = crate::lobby_os::exit_code(handle) {
                    crate::logf!("lobby: launcher exited before the switch (code {code}); see vimp-switch.log");
                    logged = true;
                }
            }
            if !logged {
                crate::logf!("lobby: could not confirm the launcher was still running; see vimp-switch.log");
            }
            crate::lobby_os::close_process(handle);
            let colour = self.ui.theme.danger;
            self.ui.notice(
                "Servers",
                "The restart did not start. See vimp-switch.log beside vimp.asi.",
                colour,
            );
        }
    }

    pub fn lobby_frame(&mut self, now: u64, world_up: bool) {
        self.ui.now = now;
        let out = self.lobby.step(world_up, now);
        if let Some(text) = out.fail_notice {
            let colour = self.ui.theme.danger;
            self.ui.notice("Servers", text, colour);
        }
        if out.opened_menu {
            crate::logf!("lobby: the world is up, offline: the server list opens (F2)");
        }
        if out.fetch_list && self.lobby.begin_refresh() {
            self.spawn_refresh();
        }
        self.poll_workers(now);
        if out.quit_due {
            self.handle_quit_due();
        }
    }

    pub fn menu_tick(&mut self, edges: &[crate::input::KeyEdge], now: u64) -> (bool, MenuEffects) {
        self.ui.now = now;
        let typing = self.chat.typing;
        let console_open = self.console.is_open();
        for edge in edges {
            let was_open = self.menu.open;
            self.menu.on_key(
                edge.vk,
                !edge.down,
                false,
                now,
                typing,
                console_open,
                &mut self.lobby,
                &self.resources,
            );
            if !was_open && self.menu.open {
                self.refresh_menu_devices();
            }
        }
        self.menu.watch(now);
        if self.lobby.want_menu {
            self.lobby.want_menu = false;
            if !self.menu.open && !self.chat.typing && !self.console.is_open() {
                self.open_menu(SERVERS_PAGE, now);
            }
        }
        let block = self.menu.active();
        let key_still_down = self.menu.closing_key != 0
            && crate::input::raw_key_state(self.menu.closing_key as i32) < 0;
        self.menu.finish_closing(key_still_down);
        let effects = self.handle_menu_events();
        self.sync_menu_settings();
        (block, effects)
    }

    pub fn step_offline(&mut self, now: u64, env: &mut dyn HostEnv) -> ShellOutcome {
        self.ui.now = now;
        let mut outcome = ShellOutcome::default();
        let actions = self.host.step(now, env);
        let applied = self.apply_actions(actions, now);
        merge_outcome(&mut outcome, applied);
        self.sync_settings();
        self.refresh_names(env);
        self.world_ready = env.world_ready();
        self.join_progress = self.link.runtime().join_progress(now);
        self.update_join(now);
        self.sync_link(now);
        self.update_hud_state(env);
        outcome
    }

    fn refresh_hud(&mut self, now: u64, env: &dyn HostEnv) {
        if self.link.runtime().player_id().is_some() {
            if let Some(health) = env.local_health() {
                self.link.runtime_mut().set_sent_health(Some(health));
            }
        }
        let rt = self.link.runtime();
        self.ui.sent_health = rt.sent_health();
        self.ui.max_health = self.ui.max_health.max(rt.max_health());
        let player = env.player();
        let me_valid = player.is_some();
        let me_pos = player.map(|p| p.pos).unwrap_or([0.0; 3]);
        let cam = env.camera().unwrap_or_default();
        let projection = env.projection();
        let voice_on = env.voice_on();
        let remotes: Vec<HudRemote> = rt
            .world()
            .players()
            .map(|p| HudRemote {
                id: p.net,
                name: p.name.clone(),
                kind: p.kind,
                spawned: p.spawned(),
                pos: p.last_pose().map(|pose| pose.pos).unwrap_or([0.0; 3]),
                have_health: p.have_health,
                health: p.health,
                dead: p.dead,
                aiming: p.aiming,
                weapon: p.weapon,
                veh_net: p.veh_net,
                seat: p.seat,
                last_shot_local_ms: p.last_shot_local_ms,
                talking: voice_on && env.voice_talking(p.net),
                typing: p.typing_now(now),
            })
            .collect();
        let my_id = rt.player_id().map(i32::from).unwrap_or(-1);
        let seen: Vec<ListRow> = remotes
            .iter()
            .filter(|r| r.kind == vimp_ui::PLAYER_KIND && r.id != vimp_ui::MIRROR_ID)
            .map(|r| ListRow {
                id: r.id,
                name: r.name.clone(),
                dist: row_distance(r, me_valid, me_pos),
                near: true,
            })
            .collect();
        let rows = merge_rows(seen, rt.roster(), my_id);
        let me_talking = voice_on && env.voice_self_talking();
        let extra_tags = if me_valid && !self.ui.pause_hud {
            env.extra_tags(me_pos, cam, now, &self.ui.theme)
        } else {
            Vec::new()
        };
        self.hud = HudFrame {
            me_valid,
            me_pos,
            cam,
            projection,
            me_talking,
            remotes,
            rows,
            extra_tags,
        };
    }

    pub fn submit_console(&mut self, line: &str, now: u64, env: &mut dyn HostEnv) -> ShellOutcome {
        let actions = self.host.run_console_line(line, now, self.link.runtime_mut(), env);
        let outcome = self.apply_actions(actions, now);
        self.sync_settings();
        self.refresh_names(env);
        outcome
    }

    pub fn submit_chat(&mut self, line: &str, now: u64, env: &mut dyn HostEnv) -> ShellOutcome {
        let actions = self.host.run_chat_line(line, now, self.link.runtime_mut(), env);
        let outcome = self.apply_actions(actions, now);
        self.refresh_names(env);
        outcome
    }

    pub fn chat_allowed(&self) -> bool {
        self.link.runtime().player_id().is_some()
            && !self.link.runtime().server_ui().is_off(Part::Chat)
    }

    pub fn open_chat(&mut self, now: u64) -> bool {
        if self.chat.typing || !self.chat_allowed() {
            return false;
        }
        self.chat.open(now)
    }

    pub fn chat_key(&mut self, key: ChatKey, mods: ChatMods, now: u64, env: &mut dyn HostEnv) -> ShellOutcome {
        let mut outcome = ShellOutcome::default();
        if !self.chat.typing {
            return outcome;
        }
        let srv = self.link.runtime().server_chat().clone();
        let lines_typing = self.ui.settings.chat_lines_typing;
        let event = self.chat.handle_key(
            key,
            mods,
            now,
            ChatContext {
                srv: &srv,
                chat: &self.ui.chat,
                lines_typing,
                clipboard: &mut *self.clipboard,
            },
        );
        if let ChatEvent::Send(line) = event {
            let actions = self.host.run_chat_line(&line, now, self.link.runtime_mut(), env);
            let applied = self.apply_actions(actions, now);
            merge_outcome(&mut outcome, applied);
            self.refresh_names(env);
        }
        outcome
    }

    pub fn feed_events(&mut self, events: Vec<RuntimeEvent>, now: u64, env: &mut dyn HostEnv) {
        self.ui.now = now;
        for event in events {
            match event {
                RuntimeEvent::Connected { protocol, player_id } => {
                    let proto = match protocol {
                        Protocol::V3 => "v3",
                        Protocol::Legacy => "legacy",
                    };
                    self.console.log(&format!("connected: player #{player_id} ({proto})"));
                    self.ui.roster_reset();
                }
                RuntimeEvent::Refused { reason, detail } => {
                    let mut msg = format!("refused by the server: {reason}");
                    if let Some(detail) = detail {
                        if !detail.is_empty() {
                            msg.push_str(&format!(" ({detail})"));
                        }
                    }
                    self.console.warning(&msg);
                }
                RuntimeEvent::Closed => {
                    self.console.warning("disconnected from the server");
                    self.ui.roster_reset();
                }
                RuntimeEvent::RemotesExpired(_) => {}
                RuntimeEvent::Chat { from, name, line } => {
                    if from == 0 {
                        let colour = self.ui.theme.sand;
                        self.ui.chat_line("", line, colour);
                    } else {
                        let colour = self.ui.theme.name_colour(u32::from(from));
                        let shown = if name.is_empty() { format!("#{from}") } else { name };
                        self.ui.chat_line(shown, line, colour);
                    }
                }
                RuntimeEvent::RosterUpdated { players, first } => {
                    self.ui.set_roster(self.link.runtime().roster().clone());
                    if first {
                        self.console.log(&format!("players: {players} in the server"));
                    }
                }
                RuntimeEvent::RosterUnreadable { bytes } => {
                    self.console.warning(&format!("players list unreadable ({bytes} bytes)"));
                }
                RuntimeEvent::ServerUiChanged { .. } => {}
                RuntimeEvent::ResmonAnswer { .. } => {}
                RuntimeEvent::ResmonUnreadable { bytes } => {
                    self.console.warning(&format!("resmon: unreadable answer ({bytes} bytes)"));
                }
                RuntimeEvent::Devtools { allowed } => {
                    if !allowed {
                        self.console.warning("nui_devtools: this server turns DevTools off (vimp_nui_devtools off; vimp.nui_devtools allows them)");
                    } else if env.nui_devtools() {
                        self.console.output("opening NUI DevTools window...");
                    } else {
                        self.console.warning("no NUI window running yet (join a server with a resource page first)");
                    }
                }
                RuntimeEvent::NetLostShown { after_s, countdown_s } => {
                    self.pending_logs.push(format!(
                        "net: nothing from the server for {after_s} s: the connection-lost box counts down {countdown_s} s"
                    ));
                }
                RuntimeEvent::NetLostBack => {
                    self.pending_logs.push("net: the server answers again: the connection-lost box goes".to_string());
                }
                RuntimeEvent::NetLostDropped { silent_s } => {
                    self.pending_logs.push(format!(
                        "net: the server sent nothing for {silent_s} s: disconnected (join again from the launcher)"
                    ));
                }
            }
        }
    }

    fn refusal(&self) -> Option<String> {
        match self.link.runtime().connection_state() {
            ConnectionState::Refused { reason, detail } => Some(refusal_text(&reason, detail.as_deref())),
            _ => None,
        }
    }

    fn link_status(&self, now: u64) -> (i32, String) {
        let rt = self.link.runtime();
        let state = rt.connection_state();
        if let ConnectionState::Refused { reason, detail } = &state {
            return (3, refusal_text(reason, detail.as_deref()));
        }
        if rt.connection_lost().dropped {
            return (4, String::new());
        }
        match state {
            ConnectionState::Connected(_) => {
                if rt.last_pong().is_some_and(|at| now.saturating_sub(at) > 6000) {
                    (2, String::new())
                } else {
                    (1, String::new())
                }
            }
            ConnectionState::Probing => {
                if self.link.is_linked() {
                    (0, rt.connecting().unwrap_or("").to_string())
                } else {
                    (5, "0".to_string())
                }
            }
            ConnectionState::Closed => (4, String::new()),
            ConnectionState::Refused { .. } => (3, String::new()),
        }
    }

    fn sync_link(&mut self, now: u64) {
        let (link, reason) = self.link_status(now);
        if link != self.ui.link {
            if !self.link.runtime().server_ui().is_off(Part::Notices) {
                if let Some(text) = link_notice(link, &self.server) {
                    let colour = if link == 1 { self.ui.theme.ok } else { self.ui.theme.danger };
                    self.ui.notice("", text, colour);
                }
            }
            self.ui.set_link(link);
        }
        self.link_reason = reason;
    }

    pub fn join_open(&self) -> bool {
        self.join_open
    }

    pub fn update_join(&mut self, now: u64) -> bool {
        let rt = self.link.runtime();
        let lost = *rt.connection_lost();
        let lost_showing = lost.lost_since != 0 && !lost.dropped;
        let dropped = lost.dropped;
        let refused = matches!(rt.connection_state(), ConnectionState::Refused { .. });
        let player = rt.player_id();
        let linked = self.link.is_linked();
        let busy = self.join_progress.busy;
        let world_ready = self.world_ready;
        let open = if lost_showing {
            false
        } else if refused {
            true
        } else if player.is_none() && !dropped {
            self.join_hide_after = 0;
            linked
        } else if player.is_some() && !dropped {
            if self.join_done {
                false
            } else if busy || !world_ready {
                self.join_hide_after = 0;
                true
            } else {
                if self.join_hide_after == 0 {
                    self.join_hide_after = now + 800;
                }
                if now < self.join_hide_after {
                    true
                } else {
                    self.join_done = true;
                    false
                }
            }
        } else {
            false
        };
        self.join_open = open;
        open
    }

    pub fn join_screen_view(&self, now: u64) -> JoinScreenView {
        let mut view = JoinScreenView {
            server: self.server.clone(),
            player: self.link.runtime().config.client.name.clone(),
            ..Default::default()
        };
        let mut log = self.join_progress.log.clone();
        if let Some(refused) = self.refusal() {
            view.phase = 5;
            view.headline = "CONNECTION REFUSED".to_string();
            view.detail = refused;
            view.resource_count = self.join_progress.resource_count;
            return view;
        }
        let rt = self.link.runtime();
        if rt.player_id().is_none() {
            if log.is_empty() {
                log.push(format!("Connecting to {}", self.server));
                log.push("Sending handshake...".to_string());
            }
            if let Some(connecting) = rt.connecting() {
                view.phase = 1;
                view.headline = "CONNECTING".to_string();
                view.detail = connecting.to_string();
                view.progress = 0.18 + 0.07 * (0.5 + 0.5 * ((now % 2400) as f32 / 2400.0 * std::f32::consts::PI).sin());
                log.push(connecting.to_string());
            } else {
                view.phase = 0;
                view.headline = "FETCHING SERVER".to_string();
                view.detail = "Contacting the server and waiting for a slot...".to_string();
                view.progress = 0.1 + 0.06 * (0.5 + 0.5 * ((now % 1800) as f32 / 1800.0 * std::f32::consts::PI).sin());
            }
        } else if self.join_progress.busy {
            let p = &self.join_progress;
            let res_n = p.resource_count.max(1);
            let dl = (p.file_count as f32 / (res_n * 3 + 1) as f32).min(1.0);
            let st = p.started_count as f32 / res_n as f32;
            view.progress = 0.22 + 0.48 * dl + 0.28 * st;
            if p.started_count < p.resource_count {
                view.phase = 2;
                view.headline = if p.started_count == 0 {
                    "DOWNLOADING RESOURCES".to_string()
                } else {
                    "LOADING RESOURCES".to_string()
                };
                view.detail = if p.current.is_empty() {
                    format!("{} files from {} resources", p.file_count, p.resource_count)
                } else {
                    p.current.clone()
                };
            } else {
                view.phase = 3;
                view.headline = "STARTING RESOURCES".to_string();
                view.detail = format!("{} / {} resources", p.started_count, p.resource_count);
            }
            if log.is_empty() {
                log.push("Requesting resources...".to_string());
            }
        } else {
            view.phase = 4;
            view.headline = "ENTERING WORLD".to_string();
            view.detail = if self.world_ready {
                "Almost there...".to_string()
            } else {
                "Loading map and assets...".to_string()
            };
            view.progress = if self.world_ready { 0.97 } else { 0.88 };
            if log.is_empty() {
                log.push("Handshake complete".to_string());
            }
        }
        view.resource_count = self.join_progress.resource_count;
        view.log = log;
        view
    }

    pub fn step(&mut self, now: u64, env: &mut dyn HostEnv) -> ShellOutcome {
        self.ui.now = now;
        let mut outcome = ShellOutcome::default();
        let pose = env.player().map(|p| p.pose());
        match self.link.poll(now, pose.as_ref()) {
            Ok(step) => {
                self.last_net_error = None;
                self.feed_events(step.events, now, env);
            }
            Err(err) => {
                let msg = err.to_string();
                if self.last_net_error.as_deref() != Some(msg.as_str()) {
                    self.console.warning(&format!("network: {msg}"));
                    self.last_net_error = Some(msg);
                }
            }
        }
        let resmon = self.link.runtime_mut().resmon_mut();
        if resmon.local_due(now) {
            resmon.set_local(Vec::new());
        }
        let actions = self.host.step(now, env);
        let applied = self.apply_actions(actions, now);
        merge_outcome(&mut outcome, applied);
        if let Some(scripts) = self.link.runtime().scripts() {
            for line in scripts.profiler_said() {
                self.console.output(&line);
            }
        }
        self.sync_settings();
        self.refresh_names(env);
        self.world_ready = env.world_ready();
        self.join_progress = self.link.runtime().join_progress(now);
        self.update_join(now);
        self.sync_link(now);
        self.update_hud_state(env);
        self.refresh_hud(now, env);
        outcome
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::net::UdpSocket;

    use vimp_client::{MemoryClipboard, PlayerState, RangePlayer};
    use vimp_present::ConsoleKind;
    use vimp_ui::ApproxMetrics;

    use super::*;

    struct TestEnv {
        player: RefCell<Option<PlayerState>>,
        clock: Cell<(i32, i32)>,
        asked_clock: Cell<Option<(i32, i32)>>,
        killed: Cell<u32>,
        fps: Cell<i32>,
        server: String,
        clipboard: RefCell<String>,
        range: RefCell<Vec<RangePlayer>>,
        resource_cmds: RefCell<Vec<String>>,
        resource_line: RefCell<Option<String>>,
        test_line: RefCell<Option<String>>,
        gpu_arg: RefCell<String>,
        devtools: Cell<bool>,
        health: Cell<Option<i32>>,
        camera: RefCell<Option<Cam>>,
        projection: Cell<Projection>,
        menu: Cell<bool>,
        loadscreen: Cell<bool>,
        voice: Cell<bool>,
        talkers: RefCell<Vec<u16>>,
        self_talking: Cell<bool>,
        extra_tags: RefCell<Vec<TagView>>,
        world_ready: Cell<bool>,
    }

    impl TestEnv {
        fn new() -> Self {
            TestEnv {
                player: RefCell::new(None),
                clock: Cell::new((9, 15)),
                asked_clock: Cell::new(None),
                killed: Cell::new(0),
                fps: Cell::new(60),
                server: "Vice Beach".into(),
                clipboard: RefCell::new(String::new()),
                range: RefCell::new(Vec::new()),
                resource_cmds: RefCell::new(Vec::new()),
                resource_line: RefCell::new(None),
                test_line: RefCell::new(None),
                gpu_arg: RefCell::new(String::new()),
                devtools: Cell::new(false),
                health: Cell::new(None),
                camera: RefCell::new(None),
                projection: Cell::new(Projection::default()),
                menu: Cell::new(false),
                loadscreen: Cell::new(false),
                voice: Cell::new(false),
                talkers: RefCell::new(Vec::new()),
                self_talking: Cell::new(false),
                extra_tags: RefCell::new(Vec::new()),
                world_ready: Cell::new(true),
            }
        }
    }

    impl HostEnv for TestEnv {
        fn player(&self) -> Option<PlayerState> {
            *self.player.borrow()
        }

        fn clock(&self) -> Option<(i32, i32)> {
            Some(self.clock.get())
        }

        fn set_clock(&mut self, hours: i32, minutes: i32) {
            self.asked_clock.set(Some((hours, minutes)));
        }

        fn kill(&mut self) {
            self.killed.set(self.killed.get() + 1);
        }

        fn fps(&self) -> i32 {
            self.fps.get()
        }

        fn server_name(&self) -> &str {
            &self.server
        }

        fn set_clipboard(&mut self, text: &str) -> bool {
            if text.is_empty() {
                return false;
            }
            *self.clipboard.borrow_mut() = text.to_string();
            true
        }

        fn range_players(&self) -> Vec<RangePlayer> {
            self.range.borrow().clone()
        }

        fn resource_commands(&self) -> Vec<String> {
            self.resource_cmds.borrow().clone()
        }

        fn run_resource_command(&mut self, line: &str) -> bool {
            if self.resource_cmds.borrow().iter().any(|c| c.eq_ignore_ascii_case(line)) {
                *self.resource_line.borrow_mut() = Some(line.to_string());
                true
            } else {
                false
            }
        }

        fn run_test_command(&mut self, line: &str) -> bool {
            *self.test_line.borrow_mut() = Some(line.to_string());
            true
        }

        fn nui_gpu_diagnostics(&mut self, arg: &str) -> String {
            *self.gpu_arg.borrow_mut() = arg.to_string();
            format!("gpu: {arg}")
        }

        fn nui_devtools(&mut self) -> bool {
            self.devtools.get()
        }

        fn local_health(&self) -> Option<i32> {
            self.health.get()
        }

        fn camera(&self) -> Option<Cam> {
            *self.camera.borrow()
        }

        fn projection(&self) -> Projection {
            self.projection.get()
        }

        fn menu_open(&self) -> bool {
            self.menu.get()
        }

        fn loadscreen(&self) -> bool {
            self.loadscreen.get()
        }

        fn world_ready(&self) -> bool {
            self.world_ready.get()
        }

        fn voice_on(&self) -> bool {
            self.voice.get()
        }

        fn voice_talking(&self, id: u16) -> bool {
            self.talkers.borrow().contains(&id)
        }

        fn voice_self_talking(&self) -> bool {
            self.self_talking.get()
        }

        fn extra_tags(&self, _me_pos: [f32; 3], _cam: Cam, _now: u64, _theme: &Theme) -> Vec<TagView> {
            self.extra_tags.borrow().clone()
        }
    }

    fn shell() -> ClientShell {
        ClientShell::offline(
            RuntimeConfig::new("Ana"),
            Box::new(ApproxMetrics),
            Box::new(MemoryClipboard::default()),
        )
    }

    fn linked_shell() -> (ClientShell, UdpSocket) {
        let dummy = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = dummy.local_addr().unwrap().to_string();
        let link = ClientLink::open(&addr, RuntimeConfig::new("Ana")).unwrap();
        let shell = ClientShell::with_link(
            link,
            "Vice Beach".to_string(),
            Box::new(ApproxMetrics),
            Box::new(MemoryClipboard::default()),
        );
        (shell, dummy)
    }

    fn console_texts(shell: &ClientShell) -> Vec<(ConsoleKind, String)> {
        shell
            .console
            .lines()
            .map(|line| (line.kind, line.text.clone()))
            .collect()
    }

    #[test]
    fn console_actions_reach_console_chat_ui_and_outcome() {
        let mut s = shell();
        let mut env = TestEnv::new();
        s.console.open();
        let outcome = s.submit_console("help", 100, &mut env);
        assert!(!outcome.quit);
        let lines = console_texts(&s);
        assert!(lines.iter().any(|(k, t)| *k == ConsoleKind::Output && t == "Console: help clear voicemute voiceunmute filter resmon profiler nui_devtools nui_gpu_diagnostics settings cmdlist say quit"), "{lines:?}");
        assert!(lines.iter().any(|(_, t)| t.starts_with("Settings (")));
        assert!(!s.console.command_names().contains(&"passive".to_string()));
        assert!(s.console.command_names().contains(&"players".to_string()));
        assert!(!s.console.command_names().contains(&"ents".to_string()));

        s.submit_console("debug 1", 110, &mut env);
        assert!(s.console.command_names().contains(&"ents".to_string()));
        let logs = s.take_logs();
        assert!(logs.iter().any(|l| l == "console: debug=1 (until the game closes; vimp.ini keeps it)"), "{logs:?}");

        let outcome = s.submit_console("quit", 120, &mut env);
        assert!(outcome.quit);
        assert!(s.take_logs().iter().any(|l| l == "console: quit"));

        s.submit_console("clear", 130, &mut env);
        assert_eq!(s.console.line_count(), 0);
        s.submit_console("filter errors", 140, &mut env);
        assert_eq!(s.console.filter().level, vimp_present::FilterLevel::Errors);

        let mut player = TestEnv::new();
        *player.player.borrow_mut() = Some(PlayerState { pos: [10.0, 20.0, 30.0], heading_rad: std::f32::consts::FRAC_PI_2, alive: true });
        let before = s.ui.chat.len();
        s.apply_actions(
            vec![HostAction::ChatNote { tag: "pos".into(), text: "here".into(), tone: Tone::Aqua }],
            150,
        );
        assert_eq!(s.ui.chat.len(), before + 1);
        assert_eq!(s.ui.chat.back().unwrap().colour, s.ui.theme.aqua);
        assert_eq!(s.ui.chat.back().unwrap().name, "pos");
        s.apply_actions(vec![HostAction::ChatClear], 160);
        assert!(s.ui.chat.is_empty());
        s.apply_actions(vec![HostAction::ConsoleFilter("warnings".into())], 170);
        assert_eq!(s.console.filter().level, vimp_present::FilterLevel::Warnings);
        let o = s.apply_actions(vec![HostAction::RefreshServerInfo], 180);
        assert!(o.refresh_server_info);
        let opened = s.ui.chat.len();
        s.console.open();
        s.submit_console("say hello", 190, &mut player);
        let texts = console_texts(&s);
        assert!(texts.iter().any(|(k, t)| *k == ConsoleKind::Warning && t == "not in a server"), "{texts:?}");
        assert_eq!(s.ui.chat.len(), opened);
    }

    #[test]
    fn settings_sync_to_ui_and_bad_input_warns() {
        let mut s = shell();
        let mut env = TestEnv::new();
        s.console.open();
        s.submit_console("ui_scale 1.25", 10, &mut env);
        assert_eq!(s.ui.settings.scale, 1.25);
        assert_eq!(s.host.settings.ui_scale, 1.25);
        s.submit_console("tag_range 250", 20, &mut env);
        assert_eq!(s.ui.settings.tag_range, 250.0);
        s.submit_console("ui_scale 9", 30, &mut env);
        assert_eq!(s.host.settings.ui_scale, 1.25);
        let texts = console_texts(&s);
        assert!(texts.iter().any(|(k, t)| *k == ConsoleKind::Warning && t == "ui_scale: a number from 0.5 to 3"), "{texts:?}");
        s.submit_console("fps", 40, &mut env);
        assert!(s.host.settings.fps);
        s.submit_console("fps", 50, &mut env);
        assert!(!s.host.settings.fps);
    }

    #[test]
    fn runtime_events_become_console_lines_chat_roster_and_notices() {
        let mut s = shell();
        let mut env = TestEnv::new();
        s.ui.now = 10;
        s.feed_events(
            vec![
                RuntimeEvent::Connected { protocol: Protocol::V3, player_id: 7 },
                RuntimeEvent::Chat { from: 0, name: String::new(), line: "Welcome".into() },
                RuntimeEvent::Chat { from: 7, name: "Ana".into(), line: "/me waves".into() },
                RuntimeEvent::RosterUpdated { players: 2, first: true },
                RuntimeEvent::RosterUnreadable { bytes: 3 },
                RuntimeEvent::ResmonUnreadable { bytes: 5 },
                RuntimeEvent::Devtools { allowed: true },
                RuntimeEvent::Devtools { allowed: false },
            ],
            20,
            &mut env,
        );
        let texts = console_texts(&s);
        assert!(texts.iter().any(|(k, t)| *k == ConsoleKind::Log && t == "connected: player #7 (v3)"), "{texts:?}");
        assert!(texts.iter().any(|(k, t)| *k == ConsoleKind::Log && t == "players: 2 in the server"), "{texts:?}");
        assert!(texts.iter().any(|(k, t)| *k == ConsoleKind::Warning && t == "players list unreadable (3 bytes)"), "{texts:?}");
        assert!(texts.iter().any(|(k, t)| *k == ConsoleKind::Warning && t == "resmon: unreadable answer (5 bytes)"), "{texts:?}");
        assert!(texts.iter().any(|(k, t)| *k == ConsoleKind::Warning && t == "no NUI window running yet (join a server with a resource page first)"), "{texts:?}");
        assert!(texts.iter().any(|(k, t)| *k == ConsoleKind::Warning && t == "nui_devtools: this server turns DevTools off (vimp_nui_devtools off; vimp.nui_devtools allows them)"), "{texts:?}");
        env.devtools.set(true);
        s.feed_events(vec![RuntimeEvent::Devtools { allowed: true }], 21, &mut env);
        let texts = console_texts(&s);
        assert!(texts.iter().any(|(k, t)| *k == ConsoleKind::Output && t == "opening NUI DevTools window..."), "{texts:?}");
        assert_eq!(s.ui.chat.len(), 2);
        assert_eq!(s.ui.chat[0].name, "");
        assert_eq!(s.ui.chat[0].body, "Welcome");
        assert_eq!(s.ui.chat[0].colour, s.ui.theme.sand);
        assert_eq!(s.ui.chat[1].name, "Ana");
        assert_eq!(s.ui.chat[1].body, "/me waves");
        assert_eq!(s.ui.chat[1].colour, s.ui.theme.name_colour(7));
        assert_eq!(s.ui.chat[1].kind, vimp_ui::ChatKind::Me);
        assert!(s.ui.roster_on);
        assert_eq!(s.ui.chat[0].born, 20);

        s.feed_events(vec![RuntimeEvent::Closed], 25, &mut env);
        assert!(!s.ui.roster_on);
        let texts = console_texts(&s);
        assert!(texts.iter().any(|(k, t)| *k == ConsoleKind::Warning && t == "disconnected from the server"), "{texts:?}");
        s.feed_events(vec![RuntimeEvent::Refused { reason: "full".into(), detail: Some("48/48".into()) }], 30, &mut env);
        let texts = console_texts(&s);
        assert!(texts.iter().any(|(k, t)| *k == ConsoleKind::Warning && t == "refused by the server: full (48/48)"), "{texts:?}");

        let o = s.step(40, &mut env);
        assert!(!o.quit);
        assert_eq!(s.ui.link, 5);
        assert!(!s.console.is_open());
        assert_eq!(s.link_reason, "0");
    }

    #[test]
    fn chat_typing_completes_sends_and_records_history() {
        let mut s = shell();
        let mut env = TestEnv::new();
        s.link.runtime_mut().set_server_chat_json(r#"{"vimpChat":{"commands":["passive"]}}"#);
        assert!(!s.open_chat(0));
        s.feed_events(vec![RuntimeEvent::Connected { protocol: Protocol::V3, player_id: 7 }], 0, &mut env);
        assert!(s.chat.open(10));
        let mods = ChatMods::default();
        for ch in "/pa".chars() {
            s.chat_key(ChatKey::Char(ch), mods, 20, &mut env);
        }
        s.chat_key(ChatKey::Tab, mods, 30, &mut env);
        assert_eq!(s.chat.line.text(), "/passive ");
        s.chat_key(ChatKey::Enter, mods, 40, &mut env);
        assert!(!s.chat.typing);
        let logs = s.take_logs();
        assert!(logs.iter().any(|l| l == "chat: not sent: not in a server"), "{logs:?}");
        assert_eq!(s.chat.history.items(), &["/passive ".to_string()]);

        assert!(s.chat.open(50));
        s.chat_key(ChatKey::Up, mods, 60, &mut env);
        assert_eq!(s.chat.line.text(), "/passive ");
        s.chat_key(ChatKey::Escape, mods, 70, &mut env);
        assert!(!s.chat.typing);

        assert!(s.chat.open(80));
        s.chat.line.set("/help");
        s.chat_key(ChatKey::Enter, mods, 90, &mut env);
        let texts = console_texts(&s);
        assert!(!texts.iter().any(|(k, t)| *k == ConsoleKind::Warning && t.starts_with("no command")), "{texts:?}");
        let notes: Vec<_> = s.ui.chat.iter().map(|l| (l.name.clone(), l.body.clone())).collect();
        assert!(notes.iter().any(|(n, b)| n == "help" && b.starts_with("Yours: /help")), "{notes:?}");
    }

    #[test]
    fn resmon_command_toggles_and_local_refresh_honours_the_half_second_gate() {
        let mut s = shell();
        let mut env = TestEnv::new();
        s.console.open();
        assert!(!s.link.runtime().resmon().on);
        s.submit_console("resmon", 1000, &mut env);
        assert!(s.link.runtime().resmon().on);
        let texts = console_texts(&s);
        assert!(texts.iter().any(|(k, t)| *k == ConsoleKind::Output && t == "resmon: on (resmon again: off)"), "{texts:?}");
        s.step(1000, &mut env);
        assert!(!s.link.runtime_mut().resmon_mut().local_due(1499));
        assert!(s.link.runtime_mut().resmon_mut().local_due(1500));
        s.submit_console("resmon 0", 1600, &mut env);
        assert!(!s.link.runtime().resmon().on);
        assert!(!s.link.runtime_mut().resmon_mut().local_due(2000));
    }

    #[test]
    fn link_notices_match_the_legacy_strings() {
        assert_eq!(link_notice(0, "Vice"), None);
        assert_eq!(link_notice(1, "Vice"), Some("Connected to Vice".into()));
        assert_eq!(link_notice(2, "Vice"), Some("Lost the connection to the server".into()));
        assert_eq!(link_notice(3, "Vice"), Some("The server refused the connection".into()));
        assert_eq!(link_notice(4, "Vice"), Some("Disconnected: the server stopped answering".into()));
        assert_eq!(link_notice(5, "Vice"), None);
    }

    #[test]
    fn local_pos_fills_clipboard_and_chat_note() {
        let mut s = shell();
        let mut env = TestEnv::new();
        *env.player.borrow_mut() = Some(PlayerState { pos: [1.5, 2.5, 3.5], heading_rad: std::f32::consts::FRAC_PI_2, alive: true });
        s.console.open();
        let outcome = s.submit_console("pos", 1, &mut env);
        assert!(!outcome.quit);
        assert_eq!(*env.clipboard.borrow(), "1.5 2.5 3.5");
        let last = s.ui.chat.back().unwrap();
        assert_eq!(last.name, "pos");
        assert_eq!(last.body, "1.5 2.5 3.5 · heading 90 (copied)");
        assert_eq!(last.colour, s.ui.theme.aqua);
        assert_eq!(last.born, 1);
        let outcome = s.submit_console("kill", 2, &mut env);
        assert_eq!(env.killed.get(), 1);
        assert_eq!(s.ui.chat.back().unwrap().body, "down");
        assert_eq!(s.ui.chat.back().unwrap().colour, s.ui.theme.danger);
        s.submit_console("time 14:30", 3, &mut env);
        assert_eq!(env.asked_clock.get(), Some((14, 30)));
        assert_eq!(s.ui.chat.back().unwrap().body, "09:15 -> 14:30, only in your game");
        assert!(s.ui.chat.back().unwrap().body.contains("only in your game"));
        let o = s.step(504, &mut env);
        assert!(!o.quit);
        let _ = outcome;
    }

    #[test]
    fn join_screen_follows_legacy_phases_and_hides_after_800ms() {
        let (mut s, _dummy) = linked_shell();
        let mut env = TestEnv::new();
        let outcome = s.step(100, &mut env);
        assert!(!outcome.quit);
        assert_eq!(s.ui.link, 0);
        assert_eq!(s.link_reason, "");
        assert!(s.ui.chat.is_empty(), "{:?}", s.ui.chat);
        assert!(s.join_open());
        let v = s.join_screen_view(100);
        assert_eq!(v.phase, 0);
        assert_eq!(v.headline, "FETCHING SERVER");
        assert_eq!(v.detail, "Contacting the server and waiting for a slot...");
        assert_eq!(v.server, "Vice Beach");
        assert_eq!(v.player, "Ana");
        assert_eq!(v.log, vec!["Connecting to Vice Beach".to_string(), "Sending handshake...".to_string()]);
        let expected = 0.1 + 0.06 * (0.5 + 0.5 * ((100.0f32 / 1800.0) * std::f32::consts::PI).sin());
        assert!((v.progress - expected).abs() < 1e-6);

        let connecting = vimp_proto::Msg::connecting(s.link.runtime().session(), "Waiting for a slot");
        assert!(s.link.runtime_mut().on_datagram(&connecting, 200));
        s.step(200, &mut env);
        assert_eq!(s.ui.link, 0);
        assert_eq!(s.link_reason, "Waiting for a slot");
        let v = s.join_screen_view(200);
        assert_eq!(v.phase, 1);
        assert_eq!(v.headline, "CONNECTING");
        assert_eq!(v.detail, "Waiting for a slot");
        assert_eq!(
            v.log,
            vec!["Connecting to Vice Beach".to_string(), "Sending handshake...".to_string(), "Waiting for a slot".to_string()]
        );
        let expected = 0.18 + 0.07 * (0.5 + 0.5 * ((200.0f32 / 2400.0) * std::f32::consts::PI).sin());
        assert!((v.progress - expected).abs() < 1e-6);

        let welcome = vimp_proto::Msg::welcome_with_session(5, 20, 5000, s.link.runtime().session());
        assert!(s.link.runtime_mut().on_datagram(&welcome, 300));
        s.step(300, &mut env);
        assert_eq!(s.ui.link, 1);
        assert_eq!(s.link_reason, "");
        assert!(s.ui.notices.iter().any(|n| n.rest == "Connected to Vice Beach" && n.colour == s.ui.theme.ok), "{:?}", s.ui.notices);
        assert!(s.join_open());
        let v = s.join_screen_view(300);
        assert_eq!(v.phase, 4);
        assert_eq!(v.headline, "ENTERING WORLD");
        assert_eq!(v.detail, "Almost there...");
        assert!((v.progress - 0.97).abs() < 1e-6);
        assert_eq!(v.log, vec!["Handshake complete".to_string()]);

        s.step(1099, &mut env);
        assert!(s.join_open());
        s.step(1100, &mut env);
        assert!(!s.join_open());
        s.step(2000, &mut env);
        assert!(!s.join_open());
        assert_eq!(s.ui.link, 1);
    }

    #[test]
    fn join_screen_waits_for_world_ready_and_resource_phases_show_progress() {
        let mut s = shell();
        s.world_ready = false;
        let welcome = vimp_proto::Msg::welcome_with_session(5, 20, 5000, s.link.runtime().session());
        assert!(s.link.runtime_mut().on_datagram(&welcome, 100));
        assert!(s.update_join(100));
        assert!(s.join_open());
        let v = s.join_screen_view(100);
        assert_eq!(v.phase, 4);
        assert_eq!(v.headline, "ENTERING WORLD");
        assert_eq!(v.detail, "Loading map and assets...");
        assert!((v.progress - 0.88).abs() < 1e-6);
        assert!(s.update_join(5000));
        assert!(s.join_open());
        s.world_ready = true;
        assert!(s.update_join(5100));
        let v = s.join_screen_view(5100);
        assert_eq!(v.detail, "Almost there...");
        assert!((v.progress - 0.97).abs() < 1e-6);
        assert!(s.update_join(5899));
        assert!(!s.update_join(5900));
        assert!(!s.join_open());
        assert!(!s.update_join(7000));

        let mut s = shell();
        let welcome = vimp_proto::Msg::welcome_with_session(5, 20, 5000, s.link.runtime().session());
        assert!(s.link.runtime_mut().on_datagram(&welcome, 100));
        s.join_progress = JoinProgress {
            busy: true,
            resource_count: 4,
            file_count: 3,
            started_count: 0,
            current: "car.lua".into(),
            log: Vec::new(),
            ..Default::default()
        };
        assert!(s.update_join(100));
        let v = s.join_screen_view(100);
        assert_eq!(v.phase, 2);
        assert_eq!(v.headline, "DOWNLOADING RESOURCES");
        assert_eq!(v.detail, "car.lua");
        assert_eq!(v.resource_count, 4);
        assert_eq!(v.log, vec!["Requesting resources...".to_string()]);
        let expected = 0.22 + 0.48 * (3.0 / 13.0);
        assert!((v.progress - expected).abs() < 1e-6);

        s.join_progress.started_count = 1;
        s.join_progress.file_count = 0;
        s.join_progress.current.clear();
        s.join_progress.log = vec!["from the resource layer".into()];
        let v = s.join_screen_view(150);
        assert_eq!(v.phase, 2);
        assert_eq!(v.headline, "LOADING RESOURCES");
        assert_eq!(v.detail, "0 files from 4 resources");
        assert_eq!(v.log, vec!["from the resource layer".to_string()]);
        assert!((v.progress - (0.22 + 0.28 / 4.0)).abs() < 1e-6);

        s.join_progress.started_count = 4;
        assert!(s.update_join(5000));
        let v = s.join_screen_view(5000);
        assert_eq!(v.phase, 3);
        assert_eq!(v.headline, "STARTING RESOURCES");
        assert_eq!(v.detail, "4 / 4 resources");
        assert!((v.progress - 0.5).abs() < 1e-6);

        s.join_progress.busy = false;
        assert!(s.update_join(6000));
        assert!(s.update_join(6799));
        assert!(!s.update_join(6800));
        assert!(!s.join_open());
    }

    #[test]
    fn step_refreshes_world_ready_from_env_and_hides_join_screen_after_800ms() {
        let mut s = shell();
        let mut env = TestEnv::new();
        let welcome = vimp_proto::Msg::welcome_with_session(5, 20, 5000, s.link.runtime().session());
        assert!(s.link.runtime_mut().on_datagram(&welcome, 100));
        env.world_ready.set(false);
        s.step(100, &mut env);
        assert!(s.join_open());
        assert_eq!(s.join_screen_view(100).detail, "Loading map and assets...");
        env.world_ready.set(true);
        s.step(200, &mut env);
        assert!(s.join_open());
        let view = s.join_screen_view(200);
        assert_eq!(view.detail, "Almost there...");
        assert!((view.progress - 0.97).abs() < 1e-6);
        s.step(999, &mut env);
        assert!(s.join_open());
        s.step(1000, &mut env);
        assert!(!s.join_open());
    }

    #[test]
    fn step_feeds_the_join_screen_from_runtime_resource_blobs() {
        let mut s = shell();
        let mut env = TestEnv::new();
        let welcome = vimp_proto::Msg::welcome_with_session(5, 20, 5000, s.link.runtime().session());
        assert!(s.link.runtime_mut().on_datagram(&welcome, 100));
        let rel = |seq: u32, kind: u8, data: Vec<u8>| {
            vimp_proto::Msg::Rel {
                seq,
                item: vimp_proto::Item::Blob { kind, more: false, data },
            }
            .encode()
        };
        assert!(s
            .link
            .runtime_mut()
            .on_datagram(&rel(1, vimp_proto::blob::KIND_HELLO_LATENT, Vec::new()), 100));
        assert!(s.link.runtime_mut().on_datagram(
            &rel(
                2,
                vimp_proto::blob::KIND_FILE,
                vimp_proto::blob::file("car", "a.lua", b"abc"),
            ),
            110
        ));
        s.world_ready = true;
        env.world_ready.set(true);
        s.step(110, &mut env);
        assert!(s.join_progress.busy);
        assert_eq!(s.join_progress.resource_count, 1);
        assert_eq!(s.join_progress.file_count, 1);
        assert_eq!(s.join_progress.bytes, 3);
        assert_eq!(s.join_progress.current, "car/a.lua");
        assert_eq!(
            s.join_progress.log,
            vec!["Requesting resources...".to_string(), "Downloading car/a.lua".to_string()]
        );
        let v = s.join_screen_view(110);
        assert_eq!(v.phase, 2);
        assert_eq!(v.headline, "DOWNLOADING RESOURCES");
        assert_eq!(v.detail, "car/a.lua");
        assert_eq!(v.resource_count, 1);
        assert!(s.join_open());

        assert!(s.link.runtime_mut().on_datagram(
            &rel(
                3,
                vimp_proto::blob::KIND_START,
                vimp_proto::blob::start("car", &["a.lua".to_string()]),
            ),
            200
        ));
        s.step(200, &mut env);
        let v = s.join_screen_view(200);
        assert_eq!(v.phase, 3);
        assert_eq!(v.headline, "STARTING RESOURCES");
        assert_eq!(v.detail, "1 / 1 resources");
        assert_eq!(s.join_progress.started_count, 1);

        s.step(800, &mut env);
        assert!(!s.join_progress.busy);
        assert_eq!(s.join_screen_view(800).phase, 4);
        assert!(s.join_open());
    }

    #[test]
    fn refused_server_opens_the_join_screen_with_the_full_reason_and_badge_link_3() {
        let (mut s, _dummy) = linked_shell();
        let mut env = TestEnv::new();
        let refuse = vimp_proto::Msg::refuse_with_text("Update VI:MP", "This server runs a newer VI:MP.");
        assert!(s.link.runtime_mut().on_datagram(&refuse, 100));
        s.step(100, &mut env);
        assert_eq!(s.ui.link, 3);
        assert_eq!(s.link_reason, "This server runs a newer VI:MP.");
        assert!(s.join_open());
        assert!(s.ui.notices.iter().any(|n| n.rest == "The server refused the connection"), "{:?}", s.ui.notices);
        let texts = console_texts(&s);
        assert!(
            texts.iter().any(|(k, t)| *k == ConsoleKind::Warning && t == "refused by the server: Update VI:MP (This server runs a newer VI:MP.)"),
            "{texts:?}"
        );
        let v = s.join_screen_view(100);
        assert_eq!(v.phase, 5);
        assert_eq!(v.headline, "CONNECTION REFUSED");
        assert_eq!(v.detail, "This server runs a newer VI:MP.");

        s.step(5000, &mut env);
        assert_eq!(s.ui.link, 3);
        assert_eq!(s.link_reason, "This server runs a newer VI:MP.");
        assert!(s.join_open());
        assert!(s.link.runtime().lost_box(5000).is_none());

        let (mut plain, _dummy2) = linked_shell();
        let refuse = vimp_proto::Msg::Refuse { reason: "server full".into() }.encode();
        assert!(plain.link.runtime_mut().on_datagram(&refuse, 10));
        plain.step(10, &mut env);
        assert_eq!(plain.ui.link, 3);
        assert_eq!(plain.link_reason, "server full");
        let v = plain.join_screen_view(10);
        assert_eq!(v.phase, 5);
        assert_eq!(v.headline, "CONNECTION REFUSED");
        assert_eq!(v.detail, "server full");
    }

    #[test]
    fn badge_link_turns_amber_on_stale_pong_and_recovers() {
        let mut s = shell();
        s.server = "Vice Beach".into();
        let mut env = TestEnv::new();
        let welcome = vimp_proto::Msg::welcome_with_session(5, 20, 5000, s.link.runtime().session());
        assert!(s.link.runtime_mut().on_datagram(&welcome, 100));
        s.step(100, &mut env);
        assert_eq!(s.ui.link, 1);
        assert_eq!(s.link_reason, "");
        assert_eq!(s.link.runtime().last_pong(), None);

        let pong = vimp_proto::Msg::Pong { t: 1, server_ms: 5000 }.encode();
        assert!(s.link.runtime_mut().on_datagram(&pong, 200));
        s.step(200, &mut env);
        assert_eq!(s.ui.link, 1);
        assert_eq!(s.link.runtime().last_pong(), Some(200));

        let rel = vimp_proto::Msg::Rel {
            seq: 1,
            item: vimp_proto::Item::Blob { kind: 250, more: false, data: Vec::new() },
        }
        .encode();
        assert!(s.link.runtime_mut().on_datagram(&rel, 6250));
        s.step(6250, &mut env);
        assert_eq!(s.ui.link, 2);
        assert_eq!(s.link_reason, "");
        assert!(s.ui.notices.iter().any(|n| n.rest == "Lost the connection to the server"), "{:?}", s.ui.notices);
        assert!(s.link.runtime().lost_box(6250).is_none());

        assert!(s.link.runtime_mut().on_datagram(&pong, 6300));
        s.step(6300, &mut env);
        assert_eq!(s.ui.link, 1);
        assert_eq!(s.link.runtime().last_pong(), Some(6300));
        assert_eq!(s.ui.notices.iter().filter(|n| n.rest == "Connected to Vice Beach").count(), 2, "{:?}", s.ui.notices);
    }

    #[test]
    fn lost_box_counts_down_comes_back_and_then_drops_with_logs_and_badge() {
        let (mut s, _dummy) = linked_shell();
        let mut env = TestEnv::new();
        let welcome = vimp_proto::Msg::welcome_with_session(5, 20, 5000, s.link.runtime().session());
        assert!(s.link.runtime_mut().on_datagram(&welcome, 100));
        s.step(100, &mut env);
        assert!(s.join_open());
        assert_eq!(s.ui.link, 1);
        s.step(1000, &mut env);
        assert!(!s.join_open());
        assert_eq!(s.ui.link, 1);
        let _ = s.take_logs();

        s.step(3110, &mut env);
        let logs = s.take_logs();
        assert!(
            logs.iter().any(|l| l == "net: nothing from the server for 3 s: the connection-lost box counts down 15 s"),
            "{logs:?}"
        );
        assert!(!s.join_open());
        assert_eq!(s.ui.link, 1);
        let b = s.link.runtime().lost_box(3110).unwrap();
        assert_eq!((b.left, b.dropped), (15, false));
        assert!((b.frac - 1.0).abs() < 1e-6);

        s.step(4000, &mut env);
        assert!(s.take_logs().is_empty());
        s.step(7500, &mut env);
        assert!(s.take_logs().is_empty());
        let b = s.link.runtime().lost_box(7500).unwrap();
        assert_eq!(b.left, 11);
        assert!(!b.dropped);
        assert!((b.frac - (1.0 - 4390.0 / 15000.0)).abs() < 1e-5);

        let pong = vimp_proto::Msg::Pong { t: 1, server_ms: 7000 }.encode();
        assert!(s.link.runtime_mut().on_datagram(&pong, 8000));
        s.step(8000, &mut env);
        let logs = s.take_logs();
        assert!(logs.iter().any(|l| l == "net: the server answers again: the connection-lost box goes"), "{logs:?}");
        assert!(s.link.runtime().lost_box(8000).is_none());
        assert_eq!(s.ui.link, 1);
        assert!(!s.join_open());

        s.step(11000, &mut env);
        let logs = s.take_logs();
        assert!(
            logs.iter().any(|l| l == "net: nothing from the server for 3 s: the connection-lost box counts down 15 s"),
            "{logs:?}"
        );
        assert_eq!(s.link.runtime().lost_box(11000).unwrap().left, 15);

        s.step(26000, &mut env);
        let logs = s.take_logs();
        assert!(
            logs.iter().any(|l| l == "net: the server sent nothing for 18 s: disconnected (join again from the launcher)"),
            "{logs:?}"
        );
        assert_eq!(s.ui.link, 4);
        assert_eq!(s.link_reason, "");
        assert!(!s.join_open());
        assert_eq!(s.link.runtime().connection_state(), ConnectionState::Closed);
        assert!(s.link.runtime().player_id().is_none());
        assert!(s.ui.notices.iter().any(|n| n.rest == "Disconnected: the server stopped answering"), "{:?}", s.ui.notices);
        let texts = console_texts(&s);
        assert!(texts.iter().any(|(k, t)| *k == ConsoleKind::Warning && t == "disconnected from the server"), "{texts:?}");
        let b = s.link.runtime().lost_box(26000).unwrap();
        assert!(b.dropped);
        assert_eq!(b.left, 15);
        assert!(s.link.runtime().lost_box(26000 + 9999).is_some());
        assert!(s.link.runtime().lost_box(26000 + 10000).is_none());

        s.step(36000, &mut env);
        assert!(s.take_logs().is_empty());
        assert_eq!(s.ui.link, 4);
        assert!(s.link.runtime().lost_box(36000).is_none());
        assert!(s.link.runtime_mut().tick(37000, None).is_empty());
    }

    #[test]
    fn hud_settings_sync_and_list_key_toggle_honours_menu_and_loadscreen() {
        let mut config = RuntimeConfig::new("Ana");
        config.tag_height = 2.25;
        config.list_key_vk = i32::from(b'T');
        let mut s = ClientShell::offline(
            config,
            Box::new(ApproxMetrics),
            Box::new(MemoryClipboard::default()),
        );
        let mut env = TestEnv::new();
        s.step(0, &mut env);
        assert_eq!(s.ui.settings.tag_height, 2.25);
        assert_eq!(s.ui.settings.list_key, "T");
        assert_eq!(s.ui.settings.list_key_vk, i32::from(b'T'));
        assert!(s.ui.list_shown);

        assert!(s.handle_list_key(0x54, &env));
        assert!(!s.ui.list_shown);
        assert!(s.handle_list_key(0x54, &env));
        assert!(s.ui.list_shown);
        assert!(!s.handle_list_key(0x72, &env));
        env.menu.set(true);
        assert!(!s.handle_list_key(0x54, &env));
        assert!(s.ui.list_shown);

        env.menu.set(false);
        env.loadscreen.set(true);
        s.step(10, &mut env);
        assert!(s.ui.loadscreen);
        assert!(s.ui.pause_hud);
        env.loadscreen.set(false);
        env.menu.set(true);
        s.step(20, &mut env);
        assert!(!s.ui.loadscreen);
        assert!(s.ui.pause_hud);
        s.link.runtime_mut().config.pause_hide_hud = false;
        s.step(30, &mut env);
        assert!(!s.ui.pause_hud);
        s.link.runtime_mut().config.pause_hide_hud = true;
        env.menu.set(false);
        s.step(40, &mut env);
        assert!(!s.ui.pause_hud);

        s.ui.settings.tag_height = -1.0;
        s.ui.settings.validate();
        assert_eq!(s.ui.settings.tag_height, 1.0);
    }

    #[test]
    fn hud_refresh_collects_legacy_remotes_metadata_health_voice_and_tags() {
        let mut s = shell();
        let mut env = TestEnv::new();
        let session = s.link.runtime().session();
        let welcome = vimp_proto::Msg::welcome_with_session(5, 20, 5000, session);
        assert!(s.link.runtime_mut().on_datagram(&welcome, 5));
        let entity = vimp_proto::Msg::Rel {
            seq: 1,
            item: vimp_proto::Item::Entity { net: 9, owner: 9, kind: vimp_proto::ENTITY_PLAYER, local: 0 },
        }
        .encode();
        assert!(s.link.runtime_mut().on_datagram(&entity, 6));
        let pose = vimp_proto::Pose {
            pos: [0.0, 10.0, 0.0],
            heading: 180.0,
            vel: [1.0, 0.0, 0.0],
            flags: 2,
            rot: [0.0, 0.0],
            spin: None,
        };
        let snapshot = vimp_proto::Msg::snapshot_with_ack(1, &[vimp_proto::Moved { net: 9, t: 5000, pose }], None);
        assert!(s.link.runtime_mut().on_datagram(&snapshot, 7));
        let rels = [
            (2u32, vimp_proto::Item::Node {
                net: 9,
                node: vimp_proto::NODE_IDENTITY,
                version: 1,
                data: b"Ben".to_vec(),
            }),
            (3, vimp_proto::Item::Node {
                net: 9,
                node: vimp_proto::NODE_HEALTH,
                version: 1,
                data: vimp_proto::health(64, false),
            }),
            (4, vimp_proto::Item::Node {
                net: 9,
                node: vimp_proto::NODE_WEAPON,
                version: 1,
                data: vimp_proto::weapon(0x1234, true),
            }),
            (5, vimp_proto::Item::Node {
                net: 9,
                node: vimp_proto::NODE_TYPING,
                version: 1,
                data: vec![1],
            }),
            (6, vimp_proto::Item::Event {
                net: 9,
                t: 5000,
                event: vimp_proto::EVENT_SHOOT,
                data: Vec::new(),
            }),
        ];
        for (seq, item) in rels {
            let frame = vimp_proto::Msg::Rel { seq, item }.encode();
            assert!(s.link.runtime_mut().on_datagram(&frame, 8));
        }

        *env.player.borrow_mut() = Some(PlayerState {
            pos: [0.0, 0.0, 0.0],
            heading_rad: 0.0,
            alive: true,
        });
        *env.camera.borrow_mut() = Some(Cam::new([0.0, -5.0, 2.0], [0.0, 0.0, 0.0], 50.0));
        env.health.set(Some(0x0000_003C));
        env.voice.set(true);
        env.talkers.borrow_mut().push(9);
        env.self_talking.set(true);
        env.extra_tags.borrow_mut().push(TagView { name: "Drop".into(), ..TagView::default() });
        s.step(10, &mut env);
        s.step(20, &mut env);
        assert_eq!(s.link.runtime().sent_health(), Some(60));
        assert_eq!(s.ui.sent_health, Some(60));
        assert_eq!(s.ui.max_health, 100);
        assert_eq!(s.link.runtime().max_health(), 100);
        assert!(s.hud.me_valid);
        assert_eq!(s.hud.me_pos, [0.0, 0.0, 0.0]);
        assert!(s.hud.me_talking);
        assert_eq!(s.hud.extra_tags.len(), 1);
        assert_eq!(s.hud.remotes.len(), 1);
        let remote = &s.hud.remotes[0];
        assert_eq!(remote.id, 9);
        assert_eq!(remote.name, "Ben");
        assert_eq!(remote.kind, vimp_proto::ENTITY_PLAYER);
        assert!(remote.spawned);
        assert_eq!(remote.pos, [0.0, 10.0, 0.0]);
        assert!(remote.have_health && !remote.dead);
        assert_eq!(remote.health, 64);
        assert_eq!((remote.aiming, remote.weapon), (true, 0x1234));
        assert_eq!(remote.last_shot_local_ms, 8);
        assert!(remote.talking);
        assert!(remote.typing);
        assert_eq!(s.hud.rows.len(), 1);
        assert_eq!(s.hud.rows[0].id, 9);
        assert_eq!(s.hud.rows[0].name, "Ben");
        assert!(s.hud.rows[0].near);
        assert!((s.hud.rows[0].dist - 10.0).abs() < 1e-4);

        s.step(12_500, &mut env);
        assert!(!s.hud.remotes[0].typing);
        env.health.set(None);
        s.step(12_600, &mut env);
        assert_eq!(s.link.runtime().sent_health(), Some(60));
    }

    fn edge(vk: u32, down: bool) -> crate::input::KeyEdge {
        crate::input::KeyEdge {
            vk,
            scan: 0,
            alt: false,
            down,
        }
    }

    fn server(group: &str, label: &str, addr: &str, locked: bool) -> vimp_client::serverlist::Server {
        vimp_client::serverlist::Server {
            group: group.to_string(),
            label: label.to_string(),
            addr: addr.to_string(),
            online: true,
            same: true,
            locked,
            name: format!("{label} RP"),
            players: 10,
            max: 64,
            ping: 5,
            official: group == "public",
        }
    }

    #[test]
    fn refresh_worker_result_updates_the_list_and_logs_the_read() {
        let mut s = shell();
        s.lobby.on = true;
        assert!(s.lobby.begin_refresh());
        let (tx, rx) = mpsc::channel();
        tx.send(crate::lobby_os::RefreshDone {
            list: vec![server("public", "Big", "1.2.3.4:7788", false)],
            error: String::new(),
        })
        .unwrap();
        s.refresh_rx = Some(rx);
        s.poll_workers(500);
        assert!(s.refresh_rx.is_none());
        assert!(!s.lobby.reading);
        assert_eq!(s.lobby.read_at, 500);
        assert_eq!(s.lobby.list.len(), 1);
        assert_eq!(s.lobby.list[0].addr, "1.2.3.4:7788");
        let logs = s.take_logs();
        assert_eq!(logs, vec!["lobby: server list read: 1 servers".to_string()]);

        assert!(s.lobby.begin_refresh());
        let (tx, rx) = mpsc::channel();
        tx.send(crate::lobby_os::RefreshDone {
            list: Vec::new(),
            error: String::new(),
        })
        .unwrap();
        s.refresh_rx = Some(rx);
        s.poll_workers(700);
        assert_eq!(s.lobby.error, "no servers found");
        let logs = s.take_logs();
        assert_eq!(
            logs,
            vec!["lobby: server list read: 0 servers, no servers found".to_string()]
        );
    }

    #[test]
    fn start_worker_success_schedules_quit_and_failure_sets_the_fail_notice() {
        let mut s = shell();
        s.lobby.starting = true;
        s.start_addr = Some("1.2.3.4:7788".into());
        let (tx, rx) = mpsc::channel();
        tx.send(crate::lobby_os::StartDone {
            addr: "1.2.3.4:7788".into(),
            process: Some(42),
            why: String::new(),
        })
        .unwrap();
        s.start_rx = Some(rx);
        s.poll_workers(1000);
        assert!(s.start_rx.is_none());
        assert!(!s.lobby.starting);
        assert_eq!(s.switch_process, Some(42));
        assert_eq!(s.lobby.quit_at, 2500);
        assert!(s.start_addr.is_none());
        let logs = s.take_logs();
        assert_eq!(
            logs,
            vec![
                "lobby: 1.2.3.4:7788 picked: launcher started; check vimp-switch.log for its next steps"
                    .to_string()
            ]
        );

        s.lobby.starting = true;
        s.start_addr = Some("5.6.7.8:7788".into());
        let (tx, rx) = mpsc::channel();
        tx.send(crate::lobby_os::StartDone {
            addr: "5.6.7.8:7788".into(),
            process: None,
            why: "vimp.exe did not start".into(),
        })
        .unwrap();
        s.start_rx = Some(rx);
        s.poll_workers(1100);
        assert!(!s.lobby.starting);
        assert_eq!(s.lobby.fail, "vimp.exe did not start");
        let logs = s.take_logs();
        assert_eq!(
            logs,
            vec!["lobby: cannot start the game on 5.6.7.8:7788: vimp.exe did not start".to_string()]
        );
        s.lobby_frame(1200, false);
        assert!(s
            .ui
            .notices
            .iter()
            .any(|n| n.strong == "Servers" && n.rest == "vimp.exe did not start" && n.colour == s.ui.theme.danger));
        assert!(s.lobby.fail.is_empty());
    }

    #[test]
    fn menu_tick_opens_on_the_menu_key_refreshes_devices_and_holds_after_closing() {
        let mut s = shell();
        s.lobby.on = true;
        s.lobby.read_at = 1000;
        let (block, _) = s.menu_tick(&[edge(0x71, true)], 1000);
        assert!(block);
        assert!(s.menu.open);
        assert_eq!(s.menu.page, SERVERS_PAGE);
        assert!(s.menu.active());

        s.menu_tick(&[edge(0x71, false)], 1016);
        assert!(s.menu.open);
        let (block, effects) = s.menu_tick(&[edge(0x71, true)], 1032);
        assert!(block);
        assert!(!s.menu.open);
        assert_eq!(effects.hear_self, Some(false));
        assert!(s.menu.active());
        let mut closed_at = 1032;
        for step in 0..9 {
            closed_at = 1048 + step * 16;
            let (block, _) = s.menu_tick(&[], closed_at);
            assert!(block, "still holding on step {step}");
        }
        let (block, _) = s.menu_tick(&[], closed_at + 16);
        assert!(!block);
        assert!(!s.menu.active());
    }

    #[test]
    fn lobby_frame_auto_opens_the_servers_page_once_when_the_world_is_up() {
        let mut s = shell();
        s.lobby.on = true;
        s.lobby.read_at = 900;
        s.lobby_frame(1000, true);
        assert!(s.lobby.auto_opened);
        assert!(s.lobby.want_menu);
        s.menu_tick(&[], 1000);
        assert!(!s.lobby.want_menu);
        assert!(s.menu.open);
        assert_eq!(s.menu.page, SERVERS_PAGE);
        let view = s.menu.view(1000, &s.lobby, &s.resources);
        assert_eq!(view.title, "SERVERS");
        assert_eq!(view.rows[0].value, "Refresh");

        s.menu_tick(&[edge(0x1B, true)], 1016);
        assert!(!s.menu.open);
        let mut now = 1032;
        for _ in 0..9 {
            s.menu_tick(&[], now);
            now += 16;
        }
        s.menu_tick(&[], now);
        assert!(!s.menu.active());
        s.lobby_frame(2000, true);
        assert!(!s.lobby.want_menu);
        assert!(!s.menu.open);
    }

    #[test]
    fn pressing_a_locked_server_shows_the_password_notice_and_keeps_the_menu_open() {
        let mut s = shell();
        s.lobby.on = true;
        s.lobby.read_at = 1000;
        s.lobby.list = vec![
            server("saved", "Home", "127.0.0.1:7788", false),
            server("public", "Locked", "2.2.2.2:7788", true),
        ];
        s.menu_tick(&[edge(0x71, true)], 1000);
        assert!(s.menu.open);
        s.menu_tick(&[edge(0x28, true)], 1016);
        s.menu_tick(&[edge(0x28, true)], 1032);
        s.menu_tick(&[edge(0x0D, true)], 1048);
        assert!(s.menu.open);
        assert!(s
            .ui
            .notices
            .iter()
            .any(|n| n.strong == "Servers"
                && n.rest == "Locked RP has a password: join it from the VI:MP window"
                && n.colour == s.ui.theme.warn), "{:?}", s.ui.notices);
        assert!(s.lobby.armed.is_empty());
    }
}
