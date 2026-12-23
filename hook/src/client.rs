use vimp_client::{
    ChatContext, ChatController, ChatEvent, ChatKey, ChatMods, ClientLink, Clipboard, Host, HostAction, HostEnv,
    Part, Protocol, RuntimeConfig, RuntimeEvent, Tone,
};
use vimp_present::Console;
use vimp_ui::{Metrics, Theme, UiState};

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

pub struct ClientShell {
    pub link: ClientLink,
    pub host: Host,
    pub console: Console,
    pub chat: ChatController,
    pub ui: UiState,
    pub server: String,
    pub link_reason: String,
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
        ClientShell {
            link,
            host: Host::new(),
            console: Console::new(),
            chat: ChatController::new(),
            ui: UiState::with_metrics(metrics),
            server: label,
            link_reason: String::new(),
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
        let settings = &self.host.settings;
        self.ui.settings.tag_range = settings.tag_range;
        self.ui.settings.scale = settings.ui_scale;
        self.ui.settings.validate();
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
            }
        }
    }

    fn link_status(&self) -> (i32, String) {
        match self.link.runtime().connection_state() {
            vimp_client::ConnectionState::Connected(_) => (1, String::new()),
            vimp_client::ConnectionState::Refused { reason, detail } => {
                let mut text = reason;
                if let Some(detail) = detail {
                    if !detail.is_empty() {
                        if !text.is_empty() {
                            text.push_str(": ");
                        }
                        text.push_str(&detail);
                    }
                }
                (3, text)
            }
            vimp_client::ConnectionState::Closed => (4, String::new()),
            vimp_client::ConnectionState::Probing => {
                if self.link.is_linked() {
                    (0, String::new())
                } else {
                    (5, "0".to_string())
                }
            }
        }
    }

    fn sync_link(&mut self) {
        let (link, reason) = self.link_status();
        if link != self.ui.link {
            if let Some(text) = link_notice(link, &self.server) {
                let colour = if link == 1 { self.ui.theme.ok } else { self.ui.theme.danger };
                self.ui.notice("", text, colour);
            }
            self.ui.set_link(link);
        }
        self.link_reason = reason;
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
        self.sync_settings();
        self.refresh_names(env);
        self.sync_link();
        outcome
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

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
    }

    fn shell() -> ClientShell {
        ClientShell::offline(
            RuntimeConfig::new("Ana"),
            Box::new(ApproxMetrics),
            Box::new(MemoryClipboard::default()),
        )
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
}
