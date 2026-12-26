use std::collections::VecDeque;

use vimp_proto::blob::MAX_CHAT_CHARS;
use vimp_ui::{
    char_count, clean_paste, ChatHint, ChatKind, ChatLine, ChatView, History, LineEdit, UiSettings,
};

use crate::chatcmd::{self, ServerChat};

pub trait Clipboard {
    fn get(&mut self) -> String;
    fn set(&mut self, text: &str) -> bool;
}

#[derive(Clone, Debug, Default)]
pub struct MemoryClipboard {
    pub text: String,
}

impl Clipboard for MemoryClipboard {
    fn get(&mut self) -> String {
        self.text.clone()
    }

    fn set(&mut self, text: &str) -> bool {
        if text.is_empty() {
            return false;
        }
        self.text = text.to_string();
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatKey {
    Left,
    Right,
    Home,
    End,
    Backspace,
    Delete,
    Up,
    Down,
    PageUp,
    PageDown,
    Tab,
    Insert,
    Enter,
    Escape,
    Char(char),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChatMods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatEvent {
    None,
    Send(String),
    Closed,
}

pub struct ChatContext<'a> {
    pub srv: &'a ServerChat,
    pub chat: &'a VecDeque<ChatLine>,
    pub lines_typing: i32,
    pub clipboard: &'a mut dyn Clipboard,
}

pub fn line_text(line: &ChatLine) -> String {
    match line.kind {
        ChatKind::Player => format!("{}: {}", line.name, line.body),
        ChatKind::Me => format!("* {} {}", line.name, chatcmd::me_action(&line.body)),
        ChatKind::System | ChatKind::Note => line.body.clone(),
    }
}

pub fn picked_text(chat: &VecDeque<ChatLine>, pick: i32) -> Option<String> {
    if pick < 0 {
        return None;
    }
    let back = usize::try_from(pick).ok()?.checked_add(1)?;
    let idx = chat.len().checked_sub(back)?;
    chat.get(idx).map(line_text)
}

#[derive(Debug)]
pub struct ChatController {
    pub typing: bool,
    pub line: LineEdit,
    pub history: History,
    pub scroll: i32,
    pub pick: i32,
    pub last_edit: u64,
    pub flash: String,
    pub flash_at: u64,
    tab_base: String,
    tab_next: i32,
}

impl Default for ChatController {
    fn default() -> Self {
        ChatController {
            typing: false,
            line: LineEdit::new(),
            history: History::new(),
            scroll: 0,
            pick: -1,
            last_edit: 0,
            flash: String::new(),
            flash_at: 0,
            tab_base: String::new(),
            tab_next: -1,
        }
    }
}

impl ChatController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(&mut self, now: u64) -> bool {
        if self.typing {
            return false;
        }
        self.typing = true;
        self.line.clear();
        self.history.reset();
        self.scroll = 0;
        self.pick = -1;
        self.last_edit = now;
        self.tab_next = -1;
        self.tab_base.clear();
        true
    }

    pub fn cancel(&mut self) {
        self.typing = false;
        self.history.reset();
        self.pick = -1;
        self.tab_next = -1;
    }

    fn flash(&mut self, what: String, now: u64) {
        self.flash = what;
        self.flash_at = now;
    }

    pub fn insert_text(&mut self, text: &str, now: u64) {
        if !self.typing {
            return;
        }
        if self.line.insert(text, MAX_CHAT_CHARS) > 0 {
            self.last_edit = now;
        }
    }

    pub fn note_key(&mut self, now: u64, is_tab: bool) {
        if !self.typing {
            return;
        }
        self.last_edit = now;
        if !is_tab {
            self.tab_next = -1;
        }
    }

    fn copy(&mut self, now: u64, chat: &VecDeque<ChatLine>, clipboard: &mut dyn Clipboard) {
        if self.line.has_selection() {
            if clipboard.set(&self.line.selected()) {
                self.flash("COPIED".to_string(), now);
            }
        } else if self.pick >= 0 {
            if let Some(text) = picked_text(chat, self.pick) {
                if clipboard.set(&text) {
                    self.flash("LINE COPIED".to_string(), now);
                }
            }
        }
    }

    fn cut(&mut self, now: u64, clipboard: &mut dyn Clipboard) {
        if self.line.has_selection() && clipboard.set(&self.line.selected()) {
            self.line.erase_selection();
            self.flash("CUT".to_string(), now);
        }
    }

    fn paste(&mut self, now: u64, clipboard: &mut dyn Clipboard) {
        let clip = clipboard.get();
        if clip.is_empty() {
            return;
        }
        let n = self.line.insert(&clip, MAX_CHAT_CHARS);
        let all = char_count(&clean_paste(&clip));
        let what = if n < all { format!("PASTED {n} OF {all}") } else { "PASTED".to_string() };
        self.flash(what, now);
    }

    fn tab(&mut self, srv: &ServerChat) {
        let text = self.line.text().to_string();
        if text.is_empty() || !text.starts_with('/') || text.contains(' ') {
            return;
        }
        if self.tab_next < 0 {
            self.tab_base = text[1..].to_string();
        }
        let fit = chatcmd::matches(&self.tab_base, srv, false);
        if fit.is_empty() {
            return;
        }
        let done = chatcmd::complete(&text, &fit);
        if self.tab_next < 0 && done != text {
            self.line.set(&done);
            return;
        }
        self.tab_next = (self.tab_next + 1) % fit.len() as i32;
        let name = fit[self.tab_next as usize].name.clone();
        self.line.set(&format!("/{name}"));
    }

    pub fn handle_key(&mut self, key: ChatKey, mods: ChatMods, now: u64, ctx: ChatContext<'_>) -> ChatEvent {
        if !self.typing {
            return ChatEvent::None;
        }
        match key {
            ChatKey::Enter => {
                let event = if self.line.text().is_empty() {
                    ChatEvent::Closed
                } else {
                    ChatEvent::Send(self.line.text().to_string())
                };
                if let ChatEvent::Send(text) = &event {
                    self.history.push(text);
                }
                self.history.reset();
                self.line.clear();
                self.typing = false;
                self.tab_next = -1;
                return event;
            }
            ChatKey::Escape => {
                self.history.reset();
                self.typing = false;
                self.tab_next = -1;
                return ChatEvent::Closed;
            }
            _ => {}
        }
        if !matches!(key, ChatKey::Tab) {
            self.tab_next = -1;
        }
        self.last_edit = now;
        match key {
            ChatKey::Left => self.line.left(mods.shift, mods.ctrl),
            ChatKey::Right => self.line.right(mods.shift, mods.ctrl),
            ChatKey::Home => self.line.home(mods.shift),
            ChatKey::End => self.line.end(mods.shift),
            ChatKey::Backspace => self.line.backspace(mods.ctrl),
            ChatKey::Delete => {
                if mods.shift && self.line.has_selection() {
                    self.cut(now, ctx.clipboard);
                } else {
                    self.line.del(mods.ctrl);
                }
            }
            ChatKey::Insert => {
                if mods.ctrl {
                    self.copy(now, ctx.chat, ctx.clipboard);
                } else if mods.shift {
                    self.paste(now, ctx.clipboard);
                }
            }
            ChatKey::Up => {
                if mods.ctrl {
                    self.pick = if self.pick < 0 { self.scroll } else { self.pick + 1 };
                    let most = ctx.lines_typing.max(1);
                    if self.pick > self.scroll + most - 1 {
                        self.scroll = self.pick - most + 1;
                    }
                } else {
                    self.history.up(&mut self.line);
                }
            }
            ChatKey::Down => {
                if mods.ctrl {
                    if self.pick >= 0 {
                        self.pick -= 1;
                    }
                    if self.pick >= 0 && self.pick < self.scroll {
                        self.scroll = self.pick;
                    }
                } else {
                    self.history.down(&mut self.line);
                }
            }
            ChatKey::PageUp => self.scroll += 5,
            ChatKey::PageDown => self.scroll = (self.scroll - 5).max(0),
            ChatKey::Tab => self.tab(ctx.srv),
            ChatKey::Char(ch) => {
                if mods.ctrl && !mods.alt {
                    match ch.to_ascii_uppercase() {
                        'A' => self.line.select_all(),
                        'C' => self.copy(now, ctx.chat, ctx.clipboard),
                        'X' => self.cut(now, ctx.clipboard),
                        'V' => self.paste(now, ctx.clipboard),
                        _ => {}
                    }
                } else if mods.ctrl == mods.alt && !ch.is_control() {
                    self.line.insert_char(ch, MAX_CHAT_CHARS);
                }
            }
            ChatKey::Enter | ChatKey::Escape => unreachable!(),
        }
        ChatEvent::None
    }

    pub fn view(&mut self, settings: &UiSettings, srv: &ServerChat, lines_len: usize) -> ChatView {
        let lines = lines_len as i32;
        self.scroll = self.scroll.clamp(0, (lines - 1).max(0));
        if self.pick >= lines {
            self.pick = lines - 1;
        }
        if !self.typing {
            self.pick = -1;
        }
        let mut v = ChatView {
            typing: self.typing,
            entry: self.line.text().to_string(),
            cur: self.line.cursor(),
            sel_lo: self.line.sel_lo(),
            sel_hi: self.line.sel_hi(),
            max_chars: MAX_CHAT_CHARS,
            last_edit: self.last_edit,
            lines: settings.chat_lines.clamp(1, 30),
            lines_typing: settings.chat_lines_typing.clamp(1, 40),
            scroll: self.scroll,
            pick: self.pick,
            flash: self.flash.clone(),
            flash_at: self.flash_at,
            ..ChatView::default()
        };
        let t = self.line.text();
        if self.typing && t.starts_with('/') {
            let args = t.contains(' ');
            let w = if args {
                chatcmd::word(t)
            } else {
                let base = if self.tab_next >= 0 { self.tab_base.as_str() } else { &t[1..] };
                base.to_ascii_lowercase()
            };
            for m in chatcmd::matches(&w, srv, false) {
                if !args || m.name == w {
                    v.hints.push(ChatHint { name: m.name, args: m.args, what: m.what, server: m.server });
                }
            }
            v.hint_usage = args;
            v.hint_sel = self.tab_next.max(0) as usize;
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> ServerChat {
        chatcmd::server_chat(
            r#"{"server":"VI:MP 0.2.9","version":0,"vimpChat":{"commands":["passive","pvp","team","kick","Car"]}}"#,
        )
    }

    fn typed(c: &mut ChatController, text: &str, now: u64) {
        for ch in text.chars() {
            c.insert_text(&ch.to_string(), now);
        }
    }

    #[test]
    fn open_typing_enter_sends_and_history_walks_lines() {
        let mut c = ChatController::new();
        let mut clip = MemoryClipboard::default();
        let chat = VecDeque::new();
        let srv = server();
        assert!(c.open(100));
        assert!(!c.open(110));
        typed(&mut c, "hola", 120);
        assert_eq!(c.line.text(), "hola");
        assert_eq!(c.line.cursor(), 4);
        let ev = c.handle_key(ChatKey::Enter, ChatMods::default(), 130, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(ev, ChatEvent::Send("hola".into()));
        assert!(!c.typing);
        assert!(c.line.text().is_empty());

        assert!(c.open(200));
        typed(&mut c, "draft", 210);
        let up = ChatMods { ctrl: false, shift: false, alt: false };
        assert_eq!(c.handle_key(ChatKey::Up, up, 220, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip }), ChatEvent::None);
        assert_eq!(c.line.text(), "hola");
        c.handle_key(ChatKey::Down, up, 230, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(c.line.text(), "draft");
        assert_eq!(c.handle_key(ChatKey::Escape, up, 240, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip }), ChatEvent::Closed);
        assert!(!c.typing);

        assert!(c.open(300));
        assert_eq!(c.handle_key(ChatKey::Enter, up, 310, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip }), ChatEvent::Closed);
        assert_eq!(c.history.items().len(), 1);
    }

    #[test]
    fn selection_clipboard_shortcuts_and_flash_messages() {
        let mut c = ChatController::new();
        let mut clip = MemoryClipboard { text: "pasted text".into() };
        let chat = VecDeque::new();
        let srv = server();
        c.open(0);
        typed(&mut c, "one two", 10);
        let ctrl_shift = ChatMods { ctrl: true, shift: true, alt: false };
        let ctrl = ChatMods { ctrl: true, shift: false, alt: false };
        c.handle_key(ChatKey::Left, ctrl_shift, 20, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(c.line.selected(), "two");
        c.handle_key(ChatKey::Char('C'), ctrl, 30, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(clip.text, "two");
        assert_eq!(c.flash, "COPIED");
        assert_eq!(c.flash_at, 30);
        c.handle_key(ChatKey::Char('X'), ctrl, 40, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(c.line.text(), "one ");
        assert_eq!(c.flash, "CUT");
        clip.text = "0123456789".into();
        for _ in 0..140 {
            c.line.insert_char('a', MAX_CHAT_CHARS);
        }
        c.handle_key(ChatKey::Char('V'), ctrl, 50, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(char_count(c.line.text()), MAX_CHAT_CHARS);
        assert!(c.flash.starts_with("PASTED 9 OF 10") || c.flash.starts_with("PASTED 6 OF 10"), "{}", c.flash);
        c.line.select_all();
        c.handle_key(ChatKey::Delete, ctrl_shift, 60, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(c.line.text(), "");
        assert_eq!(c.flash, "CUT");
    }

    #[test]
    fn tab_completion_cycles_matches_and_hints_follow_the_prefix() {
        let mut c = ChatController::new();
        let mut clip = MemoryClipboard::default();
        let chat = VecDeque::new();
        let srv = server();
        c.open(0);
        typed(&mut c, "/pl", 10);
        let v = c.view(&UiSettings::default(), &srv, 0);
        assert_eq!(v.hints.len(), 1);
        assert_eq!(v.hints[0].name, "players");
        assert!(!v.hint_usage);
        c.handle_key(ChatKey::Tab, ChatMods::default(), 20, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(c.line.text(), "/players ");
        c.line.set("/pa");
        c.handle_key(ChatKey::Tab, ChatMods::default(), 30, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(c.line.text(), "/passive ");
        c.line.set("/p");
        c.handle_key(ChatKey::Tab, ChatMods::default(), 40, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        let p = chatcmd::matches("p", &srv, false);
        assert!(p.len() > 1);
        assert_eq!(c.line.text(), format!("/{}", p[0].name));
        let order: Vec<String> = (0..p.len() - 1)
            .map(|_| {
                c.handle_key(ChatKey::Tab, ChatMods::default(), 50, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
                c.line.text().to_string()
            })
            .collect();
        let mut sorted = p.iter().map(|m| format!("/{}", m.name)).collect::<Vec<_>>();
        sorted.sort();
        let mut got = order.clone();
        got.push(format!("/{}", p[0].name));
        got.sort();
        assert_eq!(got, sorted);
        c.tab_next = -1;
        c.line.set("/passive x");
        let v = c.view(&UiSettings::default(), &srv, 0);
        assert!(v.hint_usage);
        assert_eq!(v.hints.len(), 1);
        assert_eq!(v.hints[0].name, "passive");
        c.line.set("/pa x");
        let v = c.view(&UiSettings::default(), &srv, 0);
        assert!(v.hint_usage);
        assert!(v.hints.is_empty());
        c.line.set("/passive");
        let v = c.view(&UiSettings::default(), &srv, 0);
        assert!(!v.hint_usage);
        assert_eq!(v.hints.len(), 1);
        assert_eq!(v.hints[0].name, "passive");
    }

    #[test]
    fn scroll_pick_copy_and_clamping_follow_chat_lines() {
        let mut c = ChatController::new();
        let mut clip = MemoryClipboard::default();
        let srv = server();
        let mut chat = VecDeque::new();
        chat.push_back(ChatLine::player("Ana", "hola", 1, 0));
        chat.push_back(ChatLine::player("Ben", "/me waves", 2, 0));
        chat.push_back(ChatLine::note("help", "Yours: /help", 3, 0));
        chat.push_back(ChatLine::player("", "server line", 4, 0));
        c.open(0);
        let ctrl = ChatMods { ctrl: true, shift: false, alt: false };
        c.handle_key(ChatKey::PageUp, ChatMods::default(), 10, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(c.scroll, 5);
        c.handle_key(ChatKey::PageDown, ChatMods::default(), 11, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(c.scroll, 0);
        c.handle_key(ChatKey::PageUp, ChatMods::default(), 12, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        c.handle_key(ChatKey::Up, ctrl, 13, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(c.pick, 5);
        let mut v = c.view(&UiSettings::default(), &srv, chat.len());
        assert_eq!(c.scroll, 3);
        assert_eq!(v.pick, 3);
        c.handle_key(ChatKey::Char('C'), ctrl, 14, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(clip.text, "Ana: hola");
        assert_eq!(c.flash, "LINE COPIED");
        c.handle_key(ChatKey::Down, ctrl, 15, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(c.pick, 2);
        assert_eq!(c.scroll, 2);
        c.handle_key(ChatKey::Char('C'), ctrl, 16, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(clip.text, "* Ben waves");
        c.handle_key(ChatKey::Down, ctrl, 17, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        c.handle_key(ChatKey::Char('C'), ctrl, 18, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(clip.text, "Yours: /help");
        c.handle_key(ChatKey::Down, ctrl, 19, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        c.handle_key(ChatKey::Char('C'), ctrl, 20, ChatContext { srv: &srv, chat: &chat, lines_typing: 12, clipboard: &mut clip });
        assert_eq!(clip.text, "server line");
        v = c.view(&UiSettings::default(), &srv, 1);
        assert_eq!(v.pick, 0);
        assert_eq!(c.scroll, 0);
        c.cancel();
        assert_eq!(c.pick, -1);
        assert!(!c.typing);
    }
}
