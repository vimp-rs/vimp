use std::collections::VecDeque;

use vimp_ui::{ChatLine, UiSettings};

use crate::chat::{ChatContext, ChatController, ChatEvent, ChatKey, ChatMods, Clipboard};
use crate::chatcmd::ServerChat;
use crate::serverui::{Off, Part};

const VK_BACK: i32 = 0x08;
const VK_TAB: i32 = 0x09;
const VK_RETURN: i32 = 0x0D;
const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_MENU: i32 = 0x12;
const VK_CAPITAL: i32 = 0x14;
const VK_ESCAPE: i32 = 0x1B;
const VK_PRIOR: i32 = 0x21;
const VK_NEXT: i32 = 0x22;
const VK_END: i32 = 0x23;
const VK_HOME: i32 = 0x24;
const VK_LEFT: i32 = 0x25;
const VK_UP: i32 = 0x26;
const VK_RIGHT: i32 = 0x27;
const VK_DOWN: i32 = 0x28;
const VK_INSERT: i32 = 0x2D;
const VK_DELETE: i32 = 0x2E;
const VK_DIVIDE: i32 = 0x6F;
const VK_LSHIFT: i32 = 0xA0;
const VK_RSHIFT: i32 = 0xA1;
const VK_LCONTROL: i32 = 0xA2;
const VK_RCONTROL: i32 = 0xA3;
const VK_LMENU: i32 = 0xA4;
const VK_RMENU: i32 = 0xA5;

pub struct KeyState {
    pub mod_down: [bool; 256],
    pub mod_seen: i32,
    pub caps_on: bool,
    pub caps_seen: bool,
    pub chat_key: i32,
    pub chat_open_key: i32,
    pub chat_closing_key: i32,
    pub chat_hold_frames: i32,
    pub dead: char,
    pub quiet: i32,
}

impl Default for KeyState {
    fn default() -> Self {
        KeyState {
            mod_down: [false; 256],
            mod_seen: 0,
            caps_on: false,
            caps_seen: false,
            chat_key: VK_RETURN,
            chat_open_key: 0,
            chat_closing_key: 0,
            chat_hold_frames: 0,
            dead: '\0',
            quiet: 0,
        }
    }
}

pub struct KeyCfg<'a> {
    pub srv_ui: &'a Off,
    pub menu_open: bool,
    pub console_open: bool,
    pub loadscreen: bool,
    pub my_id: i32,
    pub settings: &'a UiSettings,
    pub chat_lines: &'a VecDeque<ChatLine>,
    pub srv_chat: &'a ServerChat,
}

impl KeyCfg<'_> {
    fn chat_on(&self) -> bool {
        !self.srv_ui.is_off(Part::Chat)
    }
}

pub trait Host: Clipboard {
    fn keyboard_taken(&mut self) -> bool;
    fn key_down(&mut self, vk: i32) -> bool;
    fn caps_toggle(&mut self) -> bool;
    fn layout_id(&mut self) -> u64;
    fn map_virtual_key(&mut self, vk: i32, layout: u64) -> u8;
    fn to_unicode(
        &mut self,
        vk: i32,
        scan: u8,
        shift: bool,
        ctrl: bool,
        alt: bool,
        caps: bool,
        layout: u64,
    ) -> (Vec<char>, bool);
    fn normalize_nfc(&mut self, seq: &[char]) -> Vec<char>;
    fn send_chat(&mut self, line: &str);
    fn block_keyboard(&mut self);
    fn now_ms(&mut self) -> u64;
    fn log(&mut self, line: String);
}

fn mod_held<H: Host>(host: &mut H, state: &KeyState, vk: i32) -> bool {
    let idx = vk as usize;
    (idx < 256 && state.mod_down[idx]) || host.key_down(vk)
}

fn key_chars<H: Host>(
    host: &mut H,
    state: &mut KeyState,
    vk: i32,
    mut scan: u8,
) -> (Vec<char>, bool) {
    let shift = mod_held(host, state, VK_SHIFT)
        || mod_held(host, state, VK_LSHIFT)
        || mod_held(host, state, VK_RSHIFT);
    let ctrl = mod_held(host, state, VK_CONTROL)
        || mod_held(host, state, VK_LCONTROL)
        || mod_held(host, state, VK_RCONTROL);
    let alt = mod_held(host, state, VK_MENU)
        || mod_held(host, state, VK_LMENU)
        || mod_held(host, state, VK_RMENU);
    let caps = if state.caps_seen {
        state.caps_on
    } else {
        host.caps_toggle()
    };
    if ctrl && !alt {
        return (Vec::new(), false);
    }
    if vk == VK_DIVIDE {
        return (vec!['/'], false);
    }
    let layout = host.layout_id();
    if scan == 0 {
        scan = host.map_virtual_key(vk, layout);
    }
    let (chars, dead) = host.to_unicode(vk, scan, shift, ctrl, alt, caps, layout);
    if chars.is_empty() && !dead && vk >= 0x30 && state.quiet < 8 {
        state.quiet += 1;
        host.log(format!(
            "chat: key 0x{:02X} (scan 0x{:02X}) made nothing; shift {} ctrl {} alt {}, layout {:016X}",
            vk, scan, shift as i32, ctrl as i32, alt as i32, layout
        ));
    }
    (chars, dead)
}

fn compose<H: Host>(host: &mut H, dead: char, c: char) -> Vec<char> {
    let mark = if dead == '\u{00B4}' || dead == '\'' {
        Some('\u{0301}')
    } else if dead == '\u{00A8}' || dead == '"' {
        Some('\u{0308}')
    } else if dead == '`' {
        Some('\u{0300}')
    } else if dead == '^' {
        Some('\u{0302}')
    } else if dead == '~' {
        Some('\u{0303}')
    } else {
        None
    };
    let Some(mark) = mark else {
        return vec![dead, c];
    };
    let out = host.normalize_nfc(&[c, mark]);
    if out.len() == 1 {
        return out;
    }
    if c == ' ' {
        return vec![dead];
    }
    vec![dead, c]
}

fn dispatch<H: Host>(
    host: &mut H,
    chat: &mut ChatController,
    cfg: &KeyCfg<'_>,
    key: ChatKey,
    mods: ChatMods,
    now: u64,
) -> ChatEvent {
    let ctx = ChatContext {
        srv: cfg.srv_chat,
        chat: cfg.chat_lines,
        lines_typing: cfg.settings.chat_lines_typing,
        clipboard: host,
    };
    chat.handle_key(key, mods, now, ctx)
}

pub fn on_key<H: Host>(
    host: &mut H,
    state: &mut KeyState,
    chat: &mut ChatController,
    cfg: &KeyCfg<'_>,
    key: i32,
    scan: u8,
    was_down: bool,
    is_up: bool,
) {
    if !is_up && host.keyboard_taken() {
        return;
    }
    match key {
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU
        | VK_LMENU | VK_RMENU => {
            let idx = key as usize;
            if !is_up && !state.mod_down[idx] {
                if state.mod_seen < 2 {
                    host.log(format!(
                        "chat: modifier 0x{:02X} seen by the key handler",
                        key
                    ));
                }
                state.mod_seen += 1;
            }
            state.mod_down[idx] = !is_up;
            if is_up && (key == VK_SHIFT || key == VK_LSHIFT || key == VK_RSHIFT) {
                state.mod_down[VK_SHIFT as usize] = false;
                state.mod_down[VK_LSHIFT as usize] = false;
                state.mod_down[VK_RSHIFT as usize] = false;
            }
            return;
        }
        VK_CAPITAL => {
            if !is_up && !was_down {
                state.caps_on = if state.caps_seen {
                    !state.caps_on
                } else {
                    !host.caps_toggle()
                };
                state.caps_seen = true;
            }
            return;
        }
        _ => {}
    }
    if is_up {
        if state.chat_closing_key != 0 && key == state.chat_closing_key {
            state.chat_closing_key = 0;
            state.chat_hold_frames = 6;
        }
        if key == state.chat_open_key {
            state.chat_open_key = 0;
        }
        return;
    }
    if !cfg.chat_on() || cfg.menu_open || cfg.console_open || cfg.loadscreen {
        return;
    }
    if !chat.typing {
        if key == state.chat_key && !was_down && cfg.my_id >= 0 && state.chat_closing_key == 0 {
            let now = host.now_ms();
            chat.open(now);
            state.dead = '\0';
            state.chat_open_key = key;
            host.block_keyboard();
        }
        return;
    }
    if was_down && key == state.chat_open_key {
        return;
    }
    if key == VK_RETURN {
        if !was_down {
            let now = host.now_ms();
            let ev = dispatch(host, chat, cfg, ChatKey::Enter, ChatMods::default(), now);
            if let ChatEvent::Send(text) = ev {
                host.send_chat(&text);
            }
            state.chat_closing_key = VK_RETURN;
        }
        return;
    }
    if key == VK_ESCAPE {
        let now = host.now_ms();
        dispatch(host, chat, cfg, ChatKey::Escape, ChatMods::default(), now);
        state.chat_closing_key = VK_ESCAPE;
        return;
    }
    let shift = mod_held(host, state, VK_SHIFT)
        || mod_held(host, state, VK_LSHIFT)
        || mod_held(host, state, VK_RSHIFT);
    let ctrl = mod_held(host, state, VK_CONTROL)
        || mod_held(host, state, VK_LCONTROL)
        || mod_held(host, state, VK_RCONTROL);
    let alt = mod_held(host, state, VK_MENU)
        || mod_held(host, state, VK_LMENU)
        || mod_held(host, state, VK_RMENU);
    let now = host.now_ms();
    chat.note_key(now, key == VK_TAB);
    let mods = ChatMods { ctrl, shift, alt };
    let special = match key {
        VK_LEFT => Some((ChatKey::Left, true)),
        VK_RIGHT => Some((ChatKey::Right, true)),
        VK_HOME => Some((ChatKey::Home, false)),
        VK_END => Some((ChatKey::End, false)),
        VK_BACK => Some((ChatKey::Backspace, true)),
        VK_DELETE => Some((ChatKey::Delete, false)),
        VK_INSERT => Some((ChatKey::Insert, false)),
        VK_UP => Some((ChatKey::Up, false)),
        VK_DOWN => Some((ChatKey::Down, false)),
        VK_PRIOR => Some((ChatKey::PageUp, false)),
        VK_NEXT => Some((ChatKey::PageDown, false)),
        VK_TAB => Some((ChatKey::Tab, false)),
        _ => None,
    };
    if let Some((ck, clear_dead)) = special {
        dispatch(host, chat, cfg, ck, mods, now);
        if clear_dead {
            state.dead = '\0';
        }
        return;
    }
    if ctrl && !alt {
        let ch = u32::try_from(key)
            .ok()
            .and_then(char::from_u32)
            .unwrap_or('\0');
        dispatch(host, chat, cfg, ChatKey::Char(ch), mods, now);
        return;
    }
    let (mut chars, dead) = key_chars(host, state, key, scan);
    if chars.is_empty() {
        return;
    }
    if dead {
        state.dead = chars[0];
        return;
    }
    if state.dead != '\0' {
        let dead_char = state.dead;
        let mut next = compose(host, dead_char, chars[0]);
        next.extend_from_slice(&chars[1..]);
        chars = next;
        state.dead = '\0';
    }
    let keep: String = chars
        .into_iter()
        .filter(|c| *c >= '\u{20}' && *c != '\u{7F}')
        .collect();
    if !keep.is_empty() {
        chat.insert_text(&keep, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    use crate::chatcmd::server_chat;

    struct Mock {
        events: Vec<String>,
        taken: bool,
        down: Vec<i32>,
        caps: bool,
        layout: u64,
        scan_default: u8,
        scan_map: BTreeMap<i32, u8>,
        unicode: BTreeMap<i32, (Vec<char>, bool)>,
        normalize: BTreeMap<(char, char), Vec<char>>,
        clipboard: String,
        now: u64,
        calls: Vec<String>,
        map_calls: Vec<(i32, u64)>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                events: Vec::new(),
                taken: false,
                down: Vec::new(),
                caps: false,
                layout: 0x0409_0409,
                scan_default: 0x1E,
                scan_map: BTreeMap::new(),
                unicode: BTreeMap::new(),
                normalize: BTreeMap::new(),
                clipboard: String::new(),
                now: 500,
                calls: Vec::new(),
                map_calls: Vec::new(),
            }
        }

        fn text(&mut self, vk: i32, chars: &str) {
            self.unicode
                .insert(vk, (chars.chars().collect(), false));
        }

        fn dead_key(&mut self, vk: i32, dead: char) {
            self.unicode.insert(vk, (vec![dead], true));
        }
    }

    impl Clipboard for Mock {
        fn get(&mut self) -> String {
            self.clipboard.clone()
        }

        fn set(&mut self, text: &str) -> bool {
            if text.is_empty() {
                return false;
            }
            self.clipboard = text.to_string();
            true
        }
    }

    impl Host for Mock {
        fn keyboard_taken(&mut self) -> bool {
            self.taken
        }

        fn key_down(&mut self, vk: i32) -> bool {
            self.down.contains(&vk)
        }

        fn caps_toggle(&mut self) -> bool {
            self.caps
        }

        fn layout_id(&mut self) -> u64 {
            self.layout
        }

        fn map_virtual_key(&mut self, vk: i32, layout: u64) -> u8 {
            self.map_calls.push((vk, layout));
            self.scan_map.get(&vk).copied().unwrap_or(self.scan_default)
        }

        fn to_unicode(
            &mut self,
            vk: i32,
            scan: u8,
            shift: bool,
            ctrl: bool,
            alt: bool,
            caps: bool,
            layout: u64,
        ) -> (Vec<char>, bool) {
            self.calls.push(format!(
                "vk={} scan={:02X} shift={} ctrl={} alt={} caps={} layout={:016X}",
                vk, scan, shift, ctrl, alt, caps, layout
            ));
            self.unicode
                .get(&vk)
                .cloned()
                .unwrap_or((Vec::new(), false))
        }

        fn normalize_nfc(&mut self, seq: &[char]) -> Vec<char> {
            if seq.len() == 2 {
                if let Some(out) = self.normalize.get(&(seq[0], seq[1])) {
                    return out.clone();
                }
            }
            seq.to_vec()
        }

        fn send_chat(&mut self, line: &str) {
            self.events.push(format!("send {}", line));
        }

        fn block_keyboard(&mut self) {
            self.events.push("block".to_string());
        }

        fn now_ms(&mut self) -> u64 {
            self.now
        }

        fn log(&mut self, line: String) {
            self.events.push(format!("log {}", line));
        }
    }

    struct Fix {
        ui: Off,
        settings: UiSettings,
        chat_lines: VecDeque<ChatLine>,
        srv: ServerChat,
    }

    impl Fix {
        fn new() -> Fix {
            Fix {
                ui: Off::default(),
                settings: UiSettings::default(),
                chat_lines: VecDeque::new(),
                srv: ServerChat::default(),
            }
        }

        fn cfg(&self) -> KeyCfg<'_> {
            KeyCfg {
                srv_ui: &self.ui,
                menu_open: false,
                console_open: false,
                loadscreen: false,
                my_id: 7,
                settings: &self.settings,
                chat_lines: &self.chat_lines,
                srv_chat: &self.srv,
            }
        }
    }

    const K_T: i32 = 0x54;

    fn setup() -> (Mock, KeyState, ChatController, Fix) {
        let mut state = KeyState::default();
        state.chat_key = K_T;
        (Mock::new(), state, ChatController::new(), Fix::new())
    }

    fn open_chat(host: &mut Mock, state: &mut KeyState, chat: &mut ChatController, cfg: &KeyCfg<'_>) {
        let key = state.chat_key;
        on_key(host, state, chat, cfg, key, 0, false, false);
        assert!(chat.typing);
        on_key(host, state, chat, cfg, key, 0, true, true);
        assert_eq!(state.chat_open_key, 0);
    }

    #[test]
    fn modifiers_caps_and_taken_gate() {
        let fix = Fix::new();
        let mut host = Mock::new();
        let mut state = KeyState::default();
        let mut chat = ChatController::new();
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), VK_SHIFT, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), VK_LCONTROL, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), VK_RMENU, 0, false, false);
        assert!(state.mod_down[VK_SHIFT as usize]);
        assert!(state.mod_down[VK_LCONTROL as usize]);
        assert!(state.mod_down[VK_RMENU as usize]);
        assert_eq!(
            host.events
                .iter()
                .filter(|e| e.starts_with("log chat: modifier"))
                .count(),
            2
        );
        assert!(host.events.contains(&"log chat: modifier 0x10 seen by the key handler".to_string()));
        assert!(host.events.contains(&"log chat: modifier 0xA2 seen by the key handler".to_string()));
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), VK_SHIFT, 0, true, true);
        assert!(!state.mod_down[VK_SHIFT as usize]);
        assert!(state.mod_down[VK_LCONTROL as usize]);
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), VK_LSHIFT, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), VK_RSHIFT, 0, true, true);
        assert!(!state.mod_down[VK_LSHIFT as usize]);
        assert!(!state.mod_down[VK_RSHIFT as usize]);
        host.taken = true;
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), VK_RCONTROL, 0, false, false);
        assert!(!state.mod_down[VK_RCONTROL as usize]);
        host.taken = false;
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), VK_RCONTROL, 0, false, false);
        assert!(state.mod_down[VK_RCONTROL as usize]);

        host.caps = false;
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), VK_CAPITAL, 0, false, false);
        assert!(state.caps_on);
        assert!(state.caps_seen);
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), VK_CAPITAL, 0, true, false);
        assert!(state.caps_on);
        state.caps_on = false;
        state.caps_seen = false;
        host.caps = true;
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), VK_CAPITAL, 0, false, false);
        assert!(!state.caps_on);
        assert!(state.caps_seen);
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), VK_CAPITAL, 0, false, true);
        assert!(!state.caps_on);

        let (mut host2, mut state2, mut chat2, fix2) = setup();
        let mut kc = fix2.cfg();
        kc.my_id = -1;
        on_key(&mut host2, &mut state2, &mut chat2, &kc, K_T, 0, false, false);
        assert!(!chat2.typing);
        kc.my_id = 7;
        kc.menu_open = true;
        on_key(&mut host2, &mut state2, &mut chat2, &kc, K_T, 0, false, false);
        assert!(!chat2.typing);
        kc.menu_open = false;
        kc.console_open = true;
        on_key(&mut host2, &mut state2, &mut chat2, &kc, K_T, 0, false, false);
        assert!(!chat2.typing);
        kc.console_open = false;
        kc.loadscreen = true;
        on_key(&mut host2, &mut state2, &mut chat2, &kc, K_T, 0, false, false);
        assert!(!chat2.typing);
        kc.loadscreen = false;
        state2.chat_closing_key = VK_RETURN;
        on_key(&mut host2, &mut state2, &mut chat2, &kc, K_T, 0, false, false);
        assert!(!chat2.typing);
        state2.chat_closing_key = 0;
        host2.taken = true;
        on_key(&mut host2, &mut state2, &mut chat2, &kc, K_T, 0, false, false);
        assert!(!chat2.typing);
        assert_eq!(state2.chat_open_key, 0);
        host2.taken = false;
        on_key(&mut host2, &mut state2, &mut chat2, &kc, K_T, 0, true, false);
        assert!(!chat2.typing);
        host2.now = 777;
        state2.dead = '\u{00B4}';
        on_key(&mut host2, &mut state2, &mut chat2, &kc, K_T, 0, false, false);
        assert!(chat2.typing);
        assert_eq!(state2.chat_open_key, K_T);
        assert_eq!(state2.dead, '\0');
        assert_eq!(chat2.last_edit, 777);
        assert!(host2.events.contains(&"block".to_string()));

        let mut fix3 = Fix::new();
        fix3.ui.part[Part::Chat.index()] = true;
        let mut state3 = KeyState::default();
        state3.chat_key = K_T;
        let mut chat3 = ChatController::new();
        on_key(&mut host2, &mut state3, &mut chat3, &fix3.cfg(), K_T, 0, false, false);
        assert!(!chat3.typing);
        assert_eq!(state3.chat_open_key, 0);
    }

    #[test]
    fn release_clears_open_and_closing_keys() {
        let fix = Fix::new();
        let mut host = Mock::new();
        let mut state = KeyState::default();
        let mut chat = ChatController::new();
        state.chat_open_key = K_T;
        state.chat_closing_key = VK_RETURN;
        host.taken = true;
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), VK_RETURN, 0, true, true);
        assert_eq!(state.chat_closing_key, 0);
        assert_eq!(state.chat_hold_frames, 6);
        assert_eq!(state.chat_open_key, K_T);
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), K_T, 0, true, true);
        assert_eq!(state.chat_open_key, 0);
        state.chat_closing_key = VK_ESCAPE;
        state.chat_hold_frames = 0;
        on_key(&mut host, &mut state, &mut chat, &fix.cfg(), VK_ESCAPE, 0, true, true);
        assert_eq!(state.chat_closing_key, 0);
        assert_eq!(state.chat_hold_frames, 6);
        assert!(host.events.is_empty());
    }

    #[test]
    fn open_hold_repeat_enter_escape_and_history_rules() {
        let (mut host, mut state, mut chat, fix) = setup();
        host.text(0x41, "a");
        host.text(0x42, "b");
        let cfg = fix.cfg();

        on_key(&mut host, &mut state, &mut chat, &cfg, K_T, 0, false, false);
        assert!(chat.typing);
        assert_eq!(state.chat_open_key, K_T);
        assert_eq!(chat.last_edit, 500);
        host.now = 900;
        on_key(&mut host, &mut state, &mut chat, &cfg, K_T, 0, true, false);
        assert!(chat.line.text().is_empty());
        assert_eq!(chat.last_edit, 500);
        on_key(&mut host, &mut state, &mut chat, &cfg, K_T, 0, true, true);
        assert_eq!(state.chat_open_key, 0);
        assert!(chat.typing);

        on_key(&mut host, &mut state, &mut chat, &cfg, 0x41, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x42, 0, false, false);
        assert_eq!(chat.line.text(), "ab");
        host.now = 1000;
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_RETURN, 0, false, false);
        assert!(!chat.typing);
        assert_eq!(state.chat_closing_key, VK_RETURN);
        assert!(chat.line.text().is_empty());
        assert_eq!(
            host.events.iter().filter(|e| e.starts_with("send ")).count(),
            1
        );
        assert!(host.events.contains(&"send ab".to_string()));

        on_key(&mut host, &mut state, &mut chat, &cfg, VK_RETURN, 0, true, true);
        assert_eq!(state.chat_closing_key, 0);
        assert_eq!(state.chat_hold_frames, 6);
        open_chat(&mut host, &mut state, &mut chat, &cfg);
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_UP, 0, false, false);
        assert_eq!(chat.line.text(), "ab");
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_DOWN, 0, false, false);
        assert!(chat.line.text().is_empty());
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x41, 0, false, false);
        assert_eq!(chat.line.text(), "a");
        host.events.clear();
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_RETURN, 0, true, false);
        assert!(chat.typing);
        assert_eq!(chat.line.text(), "a");
        assert!(host.events.is_empty());
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_RETURN, 0, false, false);
        assert!(host.events.contains(&"send a".to_string()));

        on_key(&mut host, &mut state, &mut chat, &cfg, VK_RETURN, 0, true, true);
        open_chat(&mut host, &mut state, &mut chat, &cfg);
        host.events.clear();
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_RETURN, 0, false, false);
        assert!(!chat.typing);
        assert_eq!(state.chat_closing_key, VK_RETURN);
        assert!(!host.events.iter().any(|e| e.starts_with("send ")));

        on_key(&mut host, &mut state, &mut chat, &cfg, VK_RETURN, 0, true, true);
        open_chat(&mut host, &mut state, &mut chat, &cfg);
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x42, 0, false, false);
        assert_eq!(chat.line.text(), "b");
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_ESCAPE, 0, false, false);
        assert!(!chat.typing);
        assert_eq!(state.chat_closing_key, VK_ESCAPE);
        assert_eq!(chat.line.text(), "b");
        assert!(!host.events.iter().any(|e| e.starts_with("send ")));
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_ESCAPE, 0, true, true);
        assert_eq!(state.chat_closing_key, 0);
        assert_eq!(state.chat_hold_frames, 6);
    }

    #[test]
    fn typing_edits_dead_keys_compose_filter_and_divide() {
        let (mut host, mut state, mut chat, fix) = setup();
        host.text(0x41, "a");
        host.text(0x42, "b");
        host.text(0x43, "c");
        host.text(0x45, "e");
        host.text(0x51, "q");
        host.text(0x20, " ");
        host.text(0x44, "a\u{7}b");
        host.dead_key(0xC0, '\u{00B4}');
        host.dead_key(0xDE, '~');
        host.normalize.insert(('e', '\u{0301}'), vec!['é']);
        let cfg = fix.cfg();
        open_chat(&mut host, &mut state, &mut chat, &cfg);

        on_key(&mut host, &mut state, &mut chat, &cfg, 0x41, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x42, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x43, 0, false, false);
        assert_eq!(chat.line.text(), "abc");
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_LEFT, 0, false, false);
        assert_eq!(chat.line.cursor(), 2);
        on_key(&mut host, &mut state, &mut chat, &cfg, 0xC0, 0, false, false);
        assert_eq!(state.dead, '\u{00B4}');
        assert_eq!(chat.line.text(), "abc");
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x45, 0, false, false);
        assert_eq!(state.dead, '\0');
        assert_eq!(chat.line.text(), "abéc");

        on_key(&mut host, &mut state, &mut chat, &cfg, 0xDE, 0, false, false);
        assert_eq!(state.dead, '~');
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x51, 0, false, false);
        assert_eq!(chat.line.text(), "abé~qc");
        on_key(&mut host, &mut state, &mut chat, &cfg, 0xDE, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x20, 0, false, false);
        assert_eq!(chat.line.text(), "abé~q~c");
        state.dead = '#';
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x41, 0, false, false);
        assert_eq!(chat.line.text(), "abé~q~#ac");
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x44, 0, false, false);
        assert_eq!(chat.line.text(), "abé~q~#aabc");

        on_key(&mut host, &mut state, &mut chat, &cfg, 0xC0, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_BACK, 0, false, false);
        assert_eq!(state.dead, '\0');
        assert_eq!(chat.line.text(), "abé~q~#aac");
        state.dead = '~';
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_RIGHT, 0, false, false);
        assert_eq!(state.dead, '\0');
        state.dead = '~';
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_LEFT, 0, false, false);
        assert_eq!(state.dead, '\0');
        state.dead = '~';
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_HOME, 0, false, false);
        assert_eq!(state.dead, '~');
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_END, 0, false, false);
        assert_eq!(state.dead, '~');
        state.dead = '\0';

        let calls_before = host.calls.len();
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_DIVIDE, 0, false, false);
        assert_eq!(host.calls.len(), calls_before);
        assert!(chat.line.text().ends_with('/'));
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_DELETE, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_INSERT, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_PRIOR, 0, false, false);
        assert_eq!(chat.scroll, 5);
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_NEXT, 0, false, false);
        assert_eq!(chat.scroll, 0);
    }

    #[test]
    fn ctrl_letters_clipboard_altgr_shift_and_caps_rules() {
        let (mut host, mut state, mut chat, fix) = setup();
        host.text(0x41, "a");
        host.text(0x42, "b");
        host.text(0x43, "c");
        host.text(0x51, "@");
        host.text(0x5A, "Z");
        let cfg = fix.cfg();
        open_chat(&mut host, &mut state, &mut chat, &cfg);
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x41, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x42, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x43, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_LCONTROL, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x41, 0, false, false);
        assert!(chat.line.has_selection());
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x43, 0, false, false);
        assert_eq!(host.clipboard, "abc");
        assert_eq!(chat.flash, "COPIED");
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x58, 0, false, false);
        assert!(chat.line.text().is_empty());
        assert_eq!(chat.flash, "CUT");
        assert_eq!(host.clipboard, "abc");
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x56, 0, false, false);
        assert_eq!(chat.line.text(), "abc");
        assert_eq!(chat.flash, "PASTED");
        let calls_before = host.calls.len();
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x42, 0, false, false);
        assert_eq!(chat.line.text(), "abc");
        assert_eq!(host.calls.len(), calls_before);
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_LCONTROL, 0, true, true);
        assert!(!state.mod_down[VK_LCONTROL as usize]);

        state.mod_down[VK_LCONTROL as usize] = true;
        state.mod_down[VK_RMENU as usize] = true;
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x51, 0, false, false);
        assert!(chat.line.text().ends_with('@'));
        assert!(host.calls.last().unwrap().contains("ctrl=true alt=true"));
        state.mod_down[VK_LCONTROL as usize] = false;
        state.mod_down[VK_RMENU as usize] = false;

        state.mod_down[VK_SHIFT as usize] = true;
        state.caps_seen = true;
        state.caps_on = true;
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x5A, 0, false, false);
        assert!(chat.line.text().ends_with('Z'));
        let last = host.calls.last().unwrap();
        assert!(last.contains("shift=true"));
        assert!(last.contains("caps=true"));
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_SHIFT, 0, true, true);
        assert!(!state.mod_down[VK_SHIFT as usize]);
    }

    #[test]
    fn key_chars_scan_quiet_log_cap_and_shift_flags() {
        let (mut host, mut state, mut chat, fix) = setup();
        let cfg = fix.cfg();
        open_chat(&mut host, &mut state, &mut chat, &cfg);
        host.now = 42;
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x20, 0x2A, false, false);
        assert_eq!(state.quiet, 0);
        assert!(host.events.iter().all(|e| !e.contains("made nothing")));
        for vk in 0x30..0x38 {
            on_key(&mut host, &mut state, &mut chat, &cfg, vk, 0, false, false);
        }
        assert_eq!(state.quiet, 8);
        let quiet_logs: Vec<&String> = host
            .events
            .iter()
            .filter(|e| e.contains("made nothing"))
            .collect();
        assert_eq!(quiet_logs.len(), 8);
        assert_eq!(
            quiet_logs[0],
            "log chat: key 0x30 (scan 0x1E) made nothing; shift 0 ctrl 0 alt 0, layout 0000000004090409"
        );
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x38, 0, false, false);
        assert_eq!(
            host.events
                .iter()
                .filter(|e| e.contains("made nothing"))
                .count(),
            8
        );
        assert_eq!(host.map_calls.len(), 9);
        assert_eq!(host.map_calls[0], (0x30, 0x0409_0409));
        let scan_calls_before = host.map_calls.len();
        host.unicode.insert(0x39, (vec!['9'], false));
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x39, 0x2B, false, false);
        assert_eq!(host.map_calls.len(), scan_calls_before);
        assert!(host.calls.last().unwrap().contains("vk=57 scan=2B"));
        assert!(chat.line.text().ends_with('9'));
        host.down.push(VK_LSHIFT);
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x39, 0x2B, false, false);
        assert!(host.calls.last().unwrap().contains("shift=true"));
        host.down.clear();
        state.caps_seen = false;
        host.caps = true;
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x39, 0x2B, false, false);
        assert!(host.calls.last().unwrap().contains("caps=true"));
        assert!(!state.caps_seen);
        host.caps = false;
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x39, 0x2B, false, false);
        assert!(host.calls.last().unwrap().contains("caps=false"));
    }

    #[test]
    fn tab_completion_routes_through_on_key() {
        let mut fix = Fix::new();
        fix.srv = server_chat(r#"{"vimpChat":{"commands":["passive","pvp","team"]}}"#);
        let (mut host, mut state, mut chat, _) = setup();
        host.text(0x2F, "/");
        host.text(0x50, "p");
        host.text(0x41, "a");
        let cfg = fix.cfg();
        open_chat(&mut host, &mut state, &mut chat, &cfg);
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x2F, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x50, 0, false, false);
        on_key(&mut host, &mut state, &mut chat, &cfg, 0x41, 0, false, false);
        assert_eq!(chat.line.text(), "/pa");
        on_key(&mut host, &mut state, &mut chat, &cfg, VK_TAB, 0, false, false);
        assert_eq!(chat.line.text(), "/passive ");
    }
}
