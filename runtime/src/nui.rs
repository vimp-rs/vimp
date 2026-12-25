use std::collections::{BTreeMap, BTreeSet};

pub const TO_FILE: u8 = 1;
pub const TO_PAGE: u8 = 2;
pub const TO_DROP: u8 = 3;
pub const TO_MESSAGE: u8 = 4;
pub const TO_FOCUS: u8 = 5;
pub const TO_REPLY: u8 = 6;
pub const TO_PFILE: u8 = 7;
pub const TO_PPAGE: u8 = 8;
pub const TO_PDROP: u8 = 9;
pub const FROM_CALL: u8 = 10;
pub const FROM_HELLO: u8 = 11;
pub const TO_PMESSAGE: u8 = 12;
pub const FROM_LOG: u8 = 13;
pub const TO_DEVTOOLS: u8 = 14;
pub const FROM_SURFACE: u8 = 15;
pub const TO_SURFACE_OFF: u8 = 16;
pub const FROM_CONSOLE: u8 = 17;
pub const FROM_GAME_VIEW: u8 = 18;
pub const K_MAX_FRAME_BYTES: u32 = 64 * 1024 * 1024;
pub const K_UI_PAGE_MARKER: &str = "__vimp_ui_page";
pub const K_DEVTOOLS_VARS: [&str; 2] =
    ["VIMP_NUI_DEVTOOLS", "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"];
pub const INVALID_SOCKET: i64 = -1;
pub const STILL_ACTIVE: u32 = 259;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendOutcome {
    Sent(usize),
    WouldBlock,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecvOutcome {
    Data(Vec<u8>),
    WouldBlock,
    Closed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageError {
    pub res: String,
    pub text: String,
    pub line: String,
}

pub trait Host {
    fn log(&mut self, line: &str);
    fn take_surface_log(&mut self) -> Vec<String>;
    fn file_exists(&mut self, path: &str) -> bool;
    fn devtools_off(&mut self) -> bool;
    fn find_game_hwnd(&mut self) -> u64;
    fn socket_tcp(&mut self) -> i64;
    fn bind_loopback(&mut self, sock: i64) -> i32;
    fn listen(&mut self, sock: i64) -> i32;
    fn listener_port(&mut self, sock: i64) -> Option<u16>;
    fn set_nonblocking(&mut self, sock: i64);
    fn set_nodelay(&mut self, sock: i64, on: bool);
    fn set_socket_bufs(&mut self, sock: i64, size: i32);
    fn close_socket(&mut self, sock: i64);
    fn env(&mut self, name: &str) -> Option<String>;
    fn set_env(&mut self, name: &str, value: Option<&str>);
    fn create_process(&mut self, cmd: &str) -> (bool, u64, u64, u32);
    fn last_error(&mut self) -> u32;
    fn set_last_error(&mut self, error: u32);
    fn close_handle(&mut self, handle: u64);
    fn accept_socket(&mut self, listen: i64) -> i64;
    fn send(&mut self, sock: i64, data: &[u8]) -> SendOutcome;
    fn recv(&mut self, sock: i64, cap: usize) -> RecvOutcome;
    fn exit_code(&mut self, proc_handle: u64) -> Option<u32>;
    fn terminate_process(&mut self, proc_handle: u64);
    fn tick_ms(&mut self) -> u64;
    fn allow_set_foreground(&mut self, pid: u32);
    fn foreground_pid(&mut self) -> u32;
    fn current_pid(&mut self) -> u32;
    fn get_cursor_pos(&mut self) -> Option<(i32, i32)>;
    fn screen_to_client(&mut self, hwnd: u64, x: i32, y: i32) -> Option<(i32, i32)>;
    fn client_size(&mut self, hwnd: u64) -> Option<(i32, i32)>;
    fn client_to_screen(&mut self, hwnd: u64, x: i32, y: i32) -> Option<(i32, i32)>;
    fn set_cursor_pos(&mut self, x: i32, y: i32) -> bool;
    fn console_said(&mut self, res: &str, level: i32, text: &str);
    fn nuisurf_set_cursor_mode(&mut self, mode: i32);
    fn nuisurf_set_draw_in_frame(&mut self, frame: bool);
    fn nuisurf_set_focus(&mut self, keyboard: bool, cursor: bool, keep: bool, page: &str);
    fn nuisurf_set_shown(&mut self, shown: bool);
    fn nuisurf_open(
        &mut self,
        section: &str,
        w: u32,
        h: u32,
        frame_event: &str,
        input_section: &str,
        input_event: &str,
    );
    fn nuisurf_cursor_pos(&mut self) -> (bool, i32, i32);
    fn nuisurf_place_cursor(&mut self, fx: f32, fy: f32) -> bool;
    fn nuisurf_failed(&mut self) -> Option<String>;
    fn nuisurf_stop(&mut self);
    fn gameview_open(&mut self, pid: u32) -> bool;
    fn gameview_close(&mut self);
}

pub struct Nui {
    exe: String,
    console_enabled: bool,
    listen: i64,
    sock: i64,
    proc_handle: Option<u64>,
    proc_id: u32,
    failed: bool,
    out: Vec<u8>,
    out_off: usize,
    in_buf: Vec<u8>,
    in_off: usize,
    pages: BTreeSet<String>,
    personal: BTreeSet<String>,
    keep_input: BTreeMap<String, bool>,
    focus_res: String,
    kb: bool,
    cursor: bool,
    ingame_wanted: bool,
    ingame: bool,
    log_window_start: u64,
    log_window_count: i32,
    said_since: u64,
    said_count: [i32; 2],
    errors: Vec<PageError>,
}

impl Nui {
    pub fn new() -> Self {
        Nui {
            exe: String::new(),
            console_enabled: false,
            listen: INVALID_SOCKET,
            sock: INVALID_SOCKET,
            proc_handle: None,
            proc_id: 0,
            failed: false,
            out: Vec::new(),
            out_off: 0,
            in_buf: Vec::new(),
            in_off: 0,
            pages: BTreeSet::new(),
            personal: BTreeSet::new(),
            keep_input: BTreeMap::new(),
            focus_res: String::new(),
            kb: false,
            cursor: false,
            ingame_wanted: false,
            ingame: false,
            log_window_start: 0,
            log_window_count: 0,
            said_since: 0,
            said_count: [0, 0],
            errors: Vec::new(),
        }
    }

    pub fn init<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        host_exe: &str,
        ingame: bool,
        cursor_mode: i32,
        in_frame: bool,
    ) {
        self.exe = host_exe.to_string();
        self.ingame_wanted = ingame;
        host.nuisurf_set_cursor_mode(cursor_mode);
        host.nuisurf_set_draw_in_frame(in_frame);
        if ingame {
            let mode = if in_frame {
                "frame: into the game's own frame"
            } else {
                "overlay: in a window over the game"
            };
            let msg = format!(
                "in-game pages: resource pages are drawn in the game's window once the page window can ({})",
                mode
            );
            self.log(host, &msg);
        }
    }

    pub fn on_console(&mut self, enabled: bool) {
        self.console_enabled = enabled;
    }

    pub fn ingame(&self) -> bool {
        self.ingame
    }

    fn log<H: Host + ?Sized>(&mut self, host: &mut H, s: &str) {
        host.log(&format!("nui: {}", s));
    }

    fn frame(&mut self, kind: u8, fields: &[&[u8]]) {
        let mut body_len: usize = 1;
        for field in fields {
            body_len += 4 + field.len();
        }
        self.out.reserve(4 + body_len);
        let n = body_len as u32;
        self.out.extend_from_slice(&n.to_le_bytes());
        self.out.push(kind);
        for field in fields {
            self.out
                .extend_from_slice(&(field.len() as u32).to_le_bytes());
            self.out.extend_from_slice(field);
        }
    }

    fn keep_input_of(&self, res: &str) -> bool {
        matches!(self.keep_input.get(res), Some(true))
    }

    fn send_focus<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        res: &str,
        keyboard: bool,
        cursor: bool,
        keep: bool,
    ) {
        if !self.ingame && (keyboard || (cursor && !keep)) && self.proc_id != 0 {
            host.allow_set_foreground(self.proc_id);
        }
        host.nuisurf_set_focus(keyboard, cursor, keep, res);
        let kb = if keyboard { "1" } else { "0" };
        let cu = if cursor { "1" } else { "0" };
        let ki = if keep { "1" } else { "0" };
        self.frame(
            TO_FOCUS,
            &[res.as_bytes(), kb.as_bytes(), cu.as_bytes(), ki.as_bytes()],
        );
    }

    fn shown_changed<H: Host + ?Sized>(&mut self, host: &mut H) {
        host.nuisurf_set_shown(!self.pages.is_empty() || !self.personal.is_empty());
    }

    fn start<H: Host + ?Sized>(&mut self, host: &mut H) {
        if self.proc_handle.is_some() || self.failed {
            return;
        }
        let off = host.devtools_off();
        if self.exe.is_empty() || !host.file_exists(&self.exe) {
            self.failed = true;
            self.log(
                host,
                "no vimp.exe to show resource pages (nui_host in vimp.ini, or VIMP_NUI_HOST); pages stay off",
            );
            return;
        }
        let game = host.find_game_hwnd();
        let listen = host.socket_tcp();
        let mut ok = listen != INVALID_SOCKET;
        if ok {
            ok = host.bind_loopback(listen) == 0;
        }
        if ok {
            ok = host.listen(listen) == 0;
        }
        let mut port = 0u16;
        if ok {
            match host.listener_port(listen) {
                Some(p) => port = p,
                None => ok = false,
            }
        }
        self.listen = listen;
        if !ok {
            self.failed = true;
            self.log(host, "cannot open a local port for the pages");
            return;
        }
        host.set_nonblocking(listen);
        let cmd = truncate_c(
            format!(
                "\"{}\" nui --port {} --hwnd {} --pid {}{}",
                self.exe,
                port,
                game,
                host.current_pid(),
                if self.ingame_wanted { " --surface" } else { "" }
            ),
            1023,
        );
        let mut hidden: Vec<(String, String)> = Vec::new();
        for name in K_DEVTOOLS_VARS {
            let value = host.env(name);
            if !off {
                continue;
            }
            let Some(value) = value else {
                continue;
            };
            if value.is_empty() {
                continue;
            }
            host.set_env(name, None);
            hidden.push((name.to_string(), value));
        }
        let (made, thread, process, pid) = host.create_process(&cmd);
        let error = host.last_error();
        for (name, value) in &hidden {
            host.set_env(name, Some(value.as_str()));
        }
        host.set_last_error(error);
        if !hidden.is_empty() {
            self.log(
                host,
                "this server turns DevTools off (vimp_nui_devtools off): the page window starts without VIMP_NUI_DEVTOOLS and WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            );
        }
        if !made {
            self.failed = true;
            let err = host.last_error();
            let msg = format!("cannot start {} (error {}); pages stay off", self.exe, err);
            self.log(host, &msg);
            return;
        }
        host.close_handle(thread);
        self.proc_handle = Some(process);
        self.proc_id = pid;
        let msg = format!("started the page window: {}", cmd);
        self.log(host, &msg);
    }

    fn close_all<H: Host + ?Sized>(&mut self, host: &mut H, why: &str) {
        host.gameview_close();
        if self.sock != INVALID_SOCKET {
            host.close_socket(self.sock);
        }
        if self.listen != INVALID_SOCKET {
            host.close_socket(self.listen);
        }
        self.sock = INVALID_SOCKET;
        self.listen = INVALID_SOCKET;
        if let Some(handle) = self.proc_handle.take() {
            host.close_handle(handle);
        }
        self.proc_id = 0;
        self.out.clear();
        self.in_buf.clear();
        self.out_off = 0;
        self.in_off = 0;
        self.pages.clear();
        self.keep_input.clear();
        self.focus_res.clear();
        self.kb = false;
        self.cursor = false;
        self.failed = true;
        self.ingame = false;
        host.nuisurf_set_focus(false, false, false, "");
        host.nuisurf_set_shown(false);
        self.log(host, why);
    }

    fn surface_off<H: Host + ?Sized>(&mut self, host: &mut H, why: &str) {
        host.gameview_close();
        self.ingame = false;
        self.ingame_wanted = false;
        host.nuisurf_set_shown(false);
        host.nuisurf_set_focus(false, false, false, "");
        let msg = format!(
            "in-game pages off: {}; pages are shown in the window over the game",
            why
        );
        self.log(host, &msg);
        self.frame(TO_SURFACE_OFF, &[]);
        if !self.focus_res.is_empty() {
            let res = self.focus_res.clone();
            let kb = self.kb;
            let cursor = self.cursor;
            let keep = self.keep_input_of(&res);
            self.send_focus(host, &res, kb, cursor, keep);
        }
    }

    pub fn page<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        res: &str,
        path: &str,
        files: &BTreeMap<String, Vec<u8>>,
    ) {
        self.start(host);
        if self.failed {
            return;
        }
        for (p, bytes) in files {
            if p == K_UI_PAGE_MARKER {
                continue;
            }
            if p.len() > 4 && p.ends_with(".lua") {
                continue;
            }
            self.frame(TO_FILE, &[res.as_bytes(), p.as_bytes(), bytes.as_slice()]);
        }
        self.frame(TO_PAGE, &[res.as_bytes(), path.as_bytes()]);
        self.pages.insert(res.to_string());
        self.shown_changed(host);
        let msg = format!("page of {}: {}", res, path);
        self.log(host, &msg);
    }

    pub fn drop<H: Host + ?Sized>(&mut self, host: &mut H, res: &str) {
        self.keep_input.remove(res);
        if !self.pages.remove(res) {
            return;
        }
        if self.focus_res.as_str() == res {
            self.focus(host, res, false, false);
        }
        self.frame(TO_DROP, &[res.as_bytes()]);
        self.shown_changed(host);
    }

    pub fn has_page(&self, res: &str) -> bool {
        self.pages.contains(res)
    }

    pub fn message(&mut self, res: &str, json: &str) {
        if self.failed || !self.pages.contains(res) {
            return;
        }
        self.frame(TO_MESSAGE, &[res.as_bytes(), json.as_bytes()]);
    }

    pub fn focus<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        res: &str,
        keyboard: bool,
        cursor: bool,
    ) {
        if self.failed || !self.pages.contains(res) {
            return;
        }
        if !keyboard && !cursor && self.focus_res.as_str() != res {
            return;
        }
        self.focus_res = if keyboard || cursor {
            res.to_string()
        } else {
            String::new()
        };
        self.kb = keyboard;
        self.cursor = cursor;
        let keep = if keyboard || cursor {
            self.keep_input_of(res)
        } else {
            false
        };
        self.send_focus(host, res, keyboard, cursor, keep);
    }

    pub fn keep_input<H: Host + ?Sized>(&mut self, host: &mut H, res: &str, keep: bool) {
        self.keep_input.insert(res.to_string(), keep);
        if !self.failed && self.focus_res.as_str() == res && (self.kb || self.cursor) {
            let kb = self.kb;
            let cursor = self.cursor;
            self.send_focus(host, res, kb, cursor, keep);
        }
    }

    pub fn focused(&self) -> bool {
        !self.focus_res.is_empty()
    }

    pub fn keeping_input(&self) -> bool {
        !self.focus_res.is_empty() && self.keep_input_of(&self.focus_res)
    }

    pub fn keyboard_taken(&self) -> bool {
        self.ingame
            && !self.focus_res.is_empty()
            && self.kb
            && !self.keep_input_of(&self.focus_res)
    }

    pub fn cursor_taken(&self) -> bool {
        !self.failed
            && !self.focus_res.is_empty()
            && self.cursor
            && !self.keep_input_of(&self.focus_res)
    }

    pub fn helper_focused<H: Host + ?Sized>(&mut self, host: &mut H) -> bool {
        if self.proc_id == 0 {
            return false;
        }
        host.foreground_pid() == self.proc_id
    }

    pub fn cursor_position<H: Host + ?Sized>(&mut self, host: &mut H) -> (bool, i32, i32) {
        if self.ingame {
            return host.nuisurf_cursor_pos();
        }
        let Some((px, py)) = host.get_cursor_pos() else {
            return (false, 0, 0);
        };
        let game = host.find_game_hwnd();
        if game == 0 {
            return (false, 0, 0);
        }
        match host.screen_to_client(game, px, py) {
            Some((x, y)) => (true, x, y),
            None => (false, 0, 0),
        }
    }

    pub fn set_cursor_location<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        x: f32,
        y: f32,
    ) -> bool {
        if self.ingame {
            let fg = host.foreground_pid();
            let cur = host.current_pid();
            return fg == cur && host.nuisurf_place_cursor(x, y);
        }
        let fg_pid = host.foreground_pid();
        if fg_pid != host.current_pid() && (self.proc_id == 0 || fg_pid != self.proc_id) {
            return false;
        }
        let game = host.find_game_hwnd();
        if game == 0 {
            return false;
        }
        let Some((w, h)) = host.client_size(game) else {
            return false;
        };
        if w <= 0 || h <= 0 {
            return false;
        }
        let cx = x.clamp(0.0, 1.0);
        let cy = y.clamp(0.0, 1.0);
        let px = (cx * w as f32) as i32;
        let py = (cy * h as f32) as i32;
        let Some((sx, sy)) = host.client_to_screen(game, px, py) else {
            return false;
        };
        host.set_cursor_pos(sx, sy)
    }

    pub fn reply(&mut self, id: u32, text: &str) {
        if self.failed {
            return;
        }
        let sid = id.to_string();
        self.frame(TO_REPLY, &[sid.as_bytes(), text.as_bytes()]);
    }

    pub fn take_errors(&mut self) -> Vec<PageError> {
        std::mem::take(&mut self.errors)
    }

    pub fn flush<H: Host + ?Sized>(&mut self, host: &mut H) {
        if self.proc_handle.is_some() && !self.failed && self.sock != INVALID_SOCKET {
            let _ = self.send_queued(host);
        }
    }

    pub fn personal_page<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        name: &str,
        path: &str,
        files: &BTreeMap<String, Vec<u8>>,
    ) {
        self.start(host);
        if self.failed {
            return;
        }
        for (p, bytes) in files {
            self.frame(TO_PFILE, &[name.as_bytes(), p.as_bytes(), bytes.as_slice()]);
        }
        self.frame(TO_PPAGE, &[name.as_bytes(), path.as_bytes()]);
        self.personal.insert(name.to_string());
        self.shown_changed(host);
        let msg = format!("personal page {}: {}", name, path);
        self.log(host, &msg);
    }

    pub fn personal_drop<H: Host + ?Sized>(&mut self, host: &mut H, name: &str) {
        if !self.personal.remove(name) {
            return;
        }
        self.frame(TO_PDROP, &[name.as_bytes()]);
        self.shown_changed(host);
    }

    pub fn personal_message(&mut self, name: &str, json: &str) {
        if self.failed || !self.personal.contains(name) {
            return;
        }
        if self.out.len().saturating_sub(self.out_off) > (4usize << 20) {
            return;
        }
        self.frame(TO_PMESSAGE, &[name.as_bytes(), json.as_bytes()]);
    }

    pub fn has_personal(&self) -> bool {
        !self.personal.is_empty()
    }

    pub fn usable(&self) -> bool {
        !self.failed
    }

    pub fn open_devtools(&mut self) -> bool {
        if self.proc_handle.is_none() || self.failed {
            return false;
        }
        self.frame(TO_DEVTOOLS, &[]);
        true
    }

    pub fn reset<H: Host + ?Sized>(&mut self, host: &mut H, keep: &str) {
        let pages: Vec<String> = self.pages.iter().cloned().collect();
        for r in pages {
            if r.as_str() != keep {
                self.drop(host, &r);
            }
        }
        self.keep_input.clear();
        self.errors.clear();
    }

    pub fn shutdown<H: Host + ?Sized>(&mut self, host: &mut H) {
        host.gameview_close();
        host.nuisurf_stop();
        if self.sock != INVALID_SOCKET {
            host.close_socket(self.sock);
        }
        if self.listen != INVALID_SOCKET {
            host.close_socket(self.listen);
        }
        self.sock = INVALID_SOCKET;
        self.listen = INVALID_SOCKET;
        if let Some(handle) = self.proc_handle.take() {
            host.terminate_process(handle);
            host.close_handle(handle);
        }
        self.proc_id = 0;
    }

    fn send_queued<H: Host + ?Sized>(&mut self, host: &mut H) -> bool {
        while self.out_off < self.out.len() {
            let rem = self.out.len() - self.out_off;
            let chunk = rem.min(1 << 20);
            let outcome = host.send(self.sock, &self.out[self.out_off..self.out_off + chunk]);
            match outcome {
                SendOutcome::Sent(n) if n > 0 => {
                    self.out_off += n;
                    continue;
                }
                SendOutcome::WouldBlock => break,
                _ => {
                    self.close_all(host, "the page window went away (send)");
                    return false;
                }
            }
        }
        compact(&mut self.out, &mut self.out_off);
        true
    }

    pub fn poll<F, H>(&mut self, host: &mut H, call: &mut F)
    where
        F: FnMut(&str, &str, &str, u32),
        H: Host + ?Sized,
    {
        if self.proc_handle.is_none() || self.failed {
            return;
        }
        if self.sock == INVALID_SOCKET {
            let handle = match self.proc_handle {
                Some(h) => h,
                None => return,
            };
            if let Some(code) = host.exit_code(handle) {
                if code != STILL_ACTIVE {
                    let why = format!("the page window ended (code {}) before it connected", code);
                    self.close_all(host, &why);
                    return;
                }
            }
            let s = host.accept_socket(self.listen);
            if s == INVALID_SOCKET {
                return;
            }
            host.set_nonblocking(s);
            host.set_nodelay(s, true);
            host.set_socket_bufs(s, 1 << 20);
            self.sock = s;
            host.close_socket(self.listen);
            self.listen = INVALID_SOCKET;
            self.log(host, "the page window connected");
        }
        if !self.send_queued(host) {
            return;
        }
        loop {
            match host.recv(self.sock, 16384) {
                RecvOutcome::Data(data) if !data.is_empty() => {
                    self.in_buf.extend_from_slice(&data);
                }
                RecvOutcome::WouldBlock => break,
                _ => {
                    self.close_all(host, "the page window went away");
                    return;
                }
            }
        }
        while self.in_buf.len().saturating_sub(self.in_off) >= 4 {
            let at = self.in_off;
            let len = u32::from_le_bytes([
                self.in_buf[at],
                self.in_buf[at + 1],
                self.in_buf[at + 2],
                self.in_buf[at + 3],
            ]);
            if len > K_MAX_FRAME_BYTES {
                self.close_all(host, "the page window sent an oversized frame");
                return;
            }
            let total = 4 + len as usize;
            if self.in_buf.len().saturating_sub(self.in_off) < total {
                break;
            }
            let body = self.in_buf[at + 4..at + total].to_vec();
            self.handle_frame(host, call, &body);
            self.in_off += total;
        }
        compact(&mut self.in_buf, &mut self.in_off);
        let lines = host.take_surface_log();
        for line in lines {
            host.log(&line);
        }
        if self.ingame_wanted {
            if let Some(why) = host.nuisurf_failed() {
                self.surface_off(host, &why);
            }
        }
    }

    fn handle_frame<F, H>(&mut self, host: &mut H, call: &mut F, body: &[u8])
    where
        F: FnMut(&str, &str, &str, u32),
        H: Host + ?Sized,
    {
        let mut pos = 0usize;
        let mut kind = 0u8;
        if !body.is_empty() {
            kind = body[0];
            pos = 1;
        }
        if kind == FROM_CALL {
            let mut res = Vec::new();
            let mut name = Vec::new();
            let mut text = Vec::new();
            let mut id = Vec::new();
            if take_field(body, &mut pos, &mut res)
                && take_field(body, &mut pos, &mut name)
                && take_field(body, &mut pos, &mut text)
                && take_field(body, &mut pos, &mut id)
            {
                let res_s = String::from_utf8_lossy(&res).into_owned();
                let name_s = String::from_utf8_lossy(&name).into_owned();
                let text_s = String::from_utf8_lossy(&text).into_owned();
                call(&res_s, &name_s, &text_s, c_strtoul_32(&id));
            }
        } else if kind == FROM_SURFACE {
            let mut section = Vec::new();
            let mut w = Vec::new();
            let mut h = Vec::new();
            let mut frame_ev = Vec::new();
            let mut input = Vec::new();
            let mut input_ev = Vec::new();
            if self.ingame_wanted
                && take_field(body, &mut pos, &mut section)
                && take_field(body, &mut pos, &mut w)
                && take_field(body, &mut pos, &mut h)
                && take_field(body, &mut pos, &mut frame_ev)
                && take_field(body, &mut pos, &mut input)
                && take_field(body, &mut pos, &mut input_ev)
            {
                let ww = c_strtoul_32(&w);
                let hh = c_strtoul_32(&h);
                if ww > 0 && hh > 0 && ww <= 16384 && hh <= 16384 {
                    if !self.ingame {
                        self.log(
                            host,
                            "the page window draws off-screen: pages are drawn in the game's window",
                        );
                    }
                    self.ingame = true;
                    let section_s = String::from_utf8_lossy(&section).into_owned();
                    let frame_s = String::from_utf8_lossy(&frame_ev).into_owned();
                    let input_s = String::from_utf8_lossy(&input).into_owned();
                    let input_ev_s = String::from_utf8_lossy(&input_ev).into_owned();
                    host.nuisurf_open(&section_s, ww, hh, &frame_s, &input_s, &input_ev_s);
                    self.shown_changed(host);
                    if !self.focus_res.is_empty() {
                        let res = self.focus_res.clone();
                        let kb = self.kb;
                        let cursor = self.cursor;
                        let keep = self.keep_input_of(&res);
                        host.nuisurf_set_focus(kb, cursor, keep, &res);
                    }
                }
            }
        } else if kind == FROM_GAME_VIEW {
            if self.ingame_wanted && !host.gameview_open(self.proc_id) {
                self.log(host, "cannot open the game view section");
            }
        } else if kind == FROM_CONSOLE {
            let mut res = Vec::new();
            let mut level = Vec::new();
            let mut text = Vec::new();
            if take_field(body, &mut pos, &mut res)
                && take_field(body, &mut pos, &mut level)
                && take_field(body, &mut pos, &mut text)
                && self.console_enabled
            {
                let now = host.tick_ms();
                if now.wrapping_sub(self.said_since) > 2000 {
                    self.said_since = now;
                    self.said_count = [0, 0];
                }
                let lv = c_atoi_32(&level);
                let bucket = usize::from(lv == 2);
                self.said_count[bucket] += 1;
                if self.said_count[bucket] <= 60 {
                    let res_s = sanitize_log(&String::from_utf8_lossy(&res));
                    let text_s = String::from_utf8_lossy(&text).into_owned();
                    host.console_said(&res_s, lv, &text_s);
                }
            }
        } else if kind == FROM_HELLO {
            self.log(host, "the page window is ready");
        } else if kind == FROM_LOG {
            let mut res = Vec::new();
            let mut msg = Vec::new();
            if take_field(body, &mut pos, &mut res) && take_field(body, &mut pos, &mut msg) {
                let now = host.tick_ms();
                if now.wrapping_sub(self.log_window_start) > 2000 {
                    self.log_window_start = now;
                    self.log_window_count = 0;
                }
                self.log_window_count += 1;
                if self.log_window_count <= 12 {
                    let res_s = String::from_utf8_lossy(&res).into_owned();
                    let msg_s = String::from_utf8_lossy(&msg).into_owned();
                    let line = format!("[{}] {}", sanitize_log(&res_s), sanitize_log(&msg_s));
                    let mut stack = Vec::new();
                    if take_field(body, &mut pos, &mut stack) {
                        let first = msg_s.split('\n').next().unwrap_or("");
                        let stack_s = String::from_utf8_lossy(&stack).into_owned();
                        self.errors.push(PageError {
                            res: res_s,
                            text: format!("{}\n{}", first, stack_s),
                            line: format!("nui: {}", line),
                        });
                    } else {
                        self.log(host, &line);
                    }
                }
            }
        }
    }
}

fn compact(buf: &mut Vec<u8>, off: &mut usize) {
    if *off == 0 {
        return;
    }
    if *off >= buf.len() {
        buf.clear();
        *off = 0;
        if buf.capacity() > (2usize << 20) {
            buf.shrink_to_fit();
        }
    } else if *off >= 65536 && *off * 2 >= buf.len() {
        buf.drain(0..*off);
        *off = 0;
    }
}

fn take_field(data: &[u8], pos: &mut usize, out: &mut Vec<u8>) -> bool {
    if data.len().saturating_sub(*pos) < 4 {
        return false;
    }
    let at = *pos;
    let len = u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) as usize;
    *pos += 4;
    if len > data.len().saturating_sub(*pos) {
        return false;
    }
    let start = *pos;
    out.clear();
    out.extend_from_slice(&data[start..start + len]);
    *pos = start + len;
    true
}

fn truncate_c(s: String, cap: usize) -> String {
    if s.len() <= cap {
        return s;
    }
    let mut end = cap;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

fn sanitize_log(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if out.len() >= 512 {
            break;
        }
        let c = if ch >= '\u{20}' && ch != '\u{7f}' {
            ch
        } else {
            ' '
        };
        out.push(c);
    }
    out
}

fn is_c_space(b: u8) -> bool {
    b == b' ' || (0x09..=0x0D).contains(&b)
}

fn c_strtoul_32(s: &[u8]) -> u32 {
    let mut i = 0usize;
    while i < s.len() && is_c_space(s[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        neg = s[i] == b'-';
        i += 1;
    }
    let start = i;
    let mut value: u64 = 0;
    while i < s.len() && s[i].is_ascii_digit() {
        let d = (s[i] - b'0') as u64;
        value = value * 10 + d;
        if value > u32::MAX as u64 {
            value = u32::MAX as u64;
        }
        i += 1;
    }
    if i == start {
        return 0;
    }
    let v = value as u32;
    if neg {
        0u32.wrapping_sub(v)
    } else {
        v
    }
}

fn c_atoi_32(s: &[u8]) -> i32 {
    let mut i = 0usize;
    while i < s.len() && is_c_space(s[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        neg = s[i] == b'-';
        i += 1;
    }
    let start = i;
    let mut value: i64 = 0;
    while i < s.len() && s[i].is_ascii_digit() {
        let d = (s[i] - b'0') as i64;
        value = (value * 10 + d).min(2_147_483_648);
        i += 1;
    }
    if i == start {
        return 0;
    }
    if neg {
        if value >= 2_147_483_648 {
            i32::MIN
        } else {
            -(value as i32)
        }
    } else if value >= 2_147_483_647 {
        i32::MAX
    } else {
        value as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        surface_logs: Vec<String>,
        file_exists_result: bool,
        devtools_off_result: bool,
        game_hwnd: u64,
        socket_result: i64,
        bind_result: i32,
        listen_result: i32,
        port_result: Option<u16>,
        env: BTreeMap<String, String>,
        create_result: (bool, u64, u64, u32),
        last_error: u32,
        accepted: VecDeque<i64>,
        send_plan: VecDeque<SendOutcome>,
        sent_data: Vec<Vec<u8>>,
        recv_plan: VecDeque<RecvOutcome>,
        recv_caps: Vec<usize>,
        exit_codes: BTreeMap<u64, u32>,
        tick: u64,
        foreground: u32,
        current_pid_value: u32,
        cursor_pos: Option<(i32, i32)>,
        screen_to_client_result: Option<(i32, i32)>,
        client_size_result: Option<(i32, i32)>,
        client_to_screen_result: Option<(i32, i32)>,
        set_cursor_pos_result: bool,
        nuisurf_failed_reason: Option<String>,
        nuisurf_cursor_result: (bool, i32, i32),
        nuisurf_place_result: bool,
        gameview_open_result: bool,
        console: Vec<(String, i32, String)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                calls: Vec::new(),
                logs: Vec::new(),
                surface_logs: Vec::new(),
                file_exists_result: true,
                devtools_off_result: false,
                game_hwnd: 4096,
                socket_result: 100,
                bind_result: 0,
                listen_result: 0,
                port_result: Some(5555),
                env: BTreeMap::new(),
                create_result: (true, 0x101, 0x102, 4242),
                last_error: 0,
                accepted: VecDeque::new(),
                send_plan: VecDeque::new(),
                sent_data: Vec::new(),
                recv_plan: VecDeque::new(),
                recv_caps: Vec::new(),
                exit_codes: BTreeMap::new(),
                tick: 0,
                foreground: 0,
                current_pid_value: 77,
                cursor_pos: None,
                screen_to_client_result: None,
                client_size_result: None,
                client_to_screen_result: None,
                set_cursor_pos_result: false,
                nuisurf_failed_reason: None,
                nuisurf_cursor_result: (false, 0, 0),
                nuisurf_place_result: false,
                gameview_open_result: true,
                console: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn take_surface_log(&mut self) -> Vec<String> {
            self.calls.push("take_surface_log".to_string());
            std::mem::take(&mut self.surface_logs)
        }

        fn file_exists(&mut self, path: &str) -> bool {
            self.calls.push(format!("file_exists:{}", path));
            self.file_exists_result
        }

        fn devtools_off(&mut self) -> bool {
            self.calls.push("devtools_off".to_string());
            self.devtools_off_result
        }

        fn find_game_hwnd(&mut self) -> u64 {
            self.calls.push("find_game_hwnd".to_string());
            self.game_hwnd
        }

        fn socket_tcp(&mut self) -> i64 {
            self.calls.push("socket_tcp".to_string());
            self.socket_result
        }

        fn bind_loopback(&mut self, sock: i64) -> i32 {
            self.calls.push(format!("bind_loopback:{}", sock));
            self.bind_result
        }

        fn listen(&mut self, sock: i64) -> i32 {
            self.calls.push(format!("listen:{}", sock));
            self.listen_result
        }

        fn listener_port(&mut self, sock: i64) -> Option<u16> {
            self.calls.push(format!("listener_port:{}", sock));
            self.port_result
        }

        fn set_nonblocking(&mut self, sock: i64) {
            self.calls.push(format!("set_nonblocking:{}", sock));
        }

        fn set_nodelay(&mut self, sock: i64, on: bool) {
            self.calls.push(format!("set_nodelay:{}:{}", sock, on));
        }

        fn set_socket_bufs(&mut self, sock: i64, size: i32) {
            self.calls.push(format!("set_socket_bufs:{}:{}", sock, size));
        }

        fn close_socket(&mut self, sock: i64) {
            self.calls.push(format!("close_socket:{}", sock));
        }

        fn env(&mut self, name: &str) -> Option<String> {
            self.calls.push(format!("env:{}", name));
            self.env.get(name).cloned()
        }

        fn set_env(&mut self, name: &str, value: Option<&str>) {
            self.calls.push(format!(
                "set_env:{}={}",
                name,
                value.unwrap_or("<null>")
            ));
            match value {
                Some(v) => {
                    self.env.insert(name.to_string(), v.to_string());
                }
                None => {
                    self.env.remove(name);
                }
            }
        }

        fn create_process(&mut self, cmd: &str) -> (bool, u64, u64, u32) {
            self.calls.push(format!("create_process:{}", cmd));
            self.create_result
        }

        fn last_error(&mut self) -> u32 {
            self.calls.push("last_error".to_string());
            self.last_error
        }

        fn set_last_error(&mut self, error: u32) {
            self.calls.push(format!("set_last_error:{}", error));
            self.last_error = error;
        }

        fn close_handle(&mut self, handle: u64) {
            self.calls.push(format!("close_handle:{}", handle));
        }

        fn accept_socket(&mut self, listen: i64) -> i64 {
            self.calls.push(format!("accept_socket:{}", listen));
            self.accepted.pop_front().unwrap_or(INVALID_SOCKET)
        }

        fn send(&mut self, sock: i64, data: &[u8]) -> SendOutcome {
            self.calls.push(format!("send:{}:{}", sock, data.len()));
            self.sent_data.push(data.to_vec());
            self.send_plan
                .pop_front()
                .unwrap_or(SendOutcome::Sent(data.len()))
        }

        fn recv(&mut self, sock: i64, cap: usize) -> RecvOutcome {
            self.calls.push(format!("recv:{}:{}", sock, cap));
            self.recv_caps.push(cap);
            self.recv_plan.pop_front().unwrap_or(RecvOutcome::WouldBlock)
        }

        fn exit_code(&mut self, proc_handle: u64) -> Option<u32> {
            self.calls.push(format!("exit_code:{}", proc_handle));
            self.exit_codes.get(&proc_handle).copied()
        }

        fn terminate_process(&mut self, proc_handle: u64) {
            self.calls.push(format!("terminate_process:{}", proc_handle));
        }

        fn tick_ms(&mut self) -> u64 {
            self.calls.push("tick_ms".to_string());
            self.tick
        }

        fn allow_set_foreground(&mut self, pid: u32) {
            self.calls.push(format!("allow_set_foreground:{}", pid));
        }

        fn foreground_pid(&mut self) -> u32 {
            self.calls.push("foreground_pid".to_string());
            self.foreground
        }

        fn current_pid(&mut self) -> u32 {
            self.calls.push("current_pid".to_string());
            self.current_pid_value
        }

        fn get_cursor_pos(&mut self) -> Option<(i32, i32)> {
            self.calls.push("get_cursor_pos".to_string());
            self.cursor_pos
        }

        fn screen_to_client(&mut self, hwnd: u64, x: i32, y: i32) -> Option<(i32, i32)> {
            self.calls
                .push(format!("screen_to_client:{}:{}:{}", hwnd, x, y));
            self.screen_to_client_result
        }

        fn client_size(&mut self, hwnd: u64) -> Option<(i32, i32)> {
            self.calls.push(format!("client_size:{}", hwnd));
            self.client_size_result
        }

        fn client_to_screen(&mut self, hwnd: u64, x: i32, y: i32) -> Option<(i32, i32)> {
            self.calls
                .push(format!("client_to_screen:{}:{}:{}", hwnd, x, y));
            self.client_to_screen_result
        }

        fn set_cursor_pos(&mut self, x: i32, y: i32) -> bool {
            self.calls.push(format!("set_cursor_pos:{}:{}", x, y));
            self.set_cursor_pos_result
        }

        fn console_said(&mut self, res: &str, level: i32, text: &str) {
            self.calls.push("console_said".to_string());
            self.console.push((res.to_string(), level, text.to_string()));
        }

        fn nuisurf_set_cursor_mode(&mut self, mode: i32) {
            self.calls.push(format!("set_cursor_mode:{}", mode));
        }

        fn nuisurf_set_draw_in_frame(&mut self, frame: bool) {
            self.calls.push(format!("set_draw_in_frame:{}", frame));
        }

        fn nuisurf_set_focus(&mut self, keyboard: bool, cursor: bool, keep: bool, page: &str) {
            self.calls.push(format!(
                "set_focus:{}:{}:{}:{}",
                keyboard as u8, cursor as u8, keep as u8, page
            ));
        }

        fn nuisurf_set_shown(&mut self, shown: bool) {
            self.calls.push(format!("set_shown:{}", shown));
        }

        fn nuisurf_open(
            &mut self,
            section: &str,
            w: u32,
            h: u32,
            frame_event: &str,
            input_section: &str,
            input_event: &str,
        ) {
            self.calls.push(format!(
                "open:{}:{}:{}:{}:{}:{}",
                section, w, h, frame_event, input_section, input_event
            ));
        }

        fn nuisurf_cursor_pos(&mut self) -> (bool, i32, i32) {
            self.calls.push("surface_cursor_pos".to_string());
            self.nuisurf_cursor_result
        }

        fn nuisurf_place_cursor(&mut self, fx: f32, fy: f32) -> bool {
            self.calls.push(format!("place_cursor:{}:{}", fx, fy));
            self.nuisurf_place_result
        }

        fn nuisurf_failed(&mut self) -> Option<String> {
            self.calls.push("surface_failed".to_string());
            self.nuisurf_failed_reason.clone()
        }

        fn nuisurf_stop(&mut self) {
            self.calls.push("surface_stop".to_string());
        }

        fn gameview_open(&mut self, pid: u32) -> bool {
            self.calls.push(format!("gameview_open:{}", pid));
            self.gameview_open_result
        }

        fn gameview_close(&mut self) {
            self.calls.push("gameview_close".to_string());
        }
    }

    fn frame_bytes(kind: u8, fields: &[&[u8]]) -> Vec<u8> {
        let mut body = vec![kind];
        for field in fields {
            body.extend_from_slice(&(field.len() as u32).to_le_bytes());
            body.extend_from_slice(field);
        }
        let mut out = (body.len() as u32).to_le_bytes().to_vec();
        out.extend_from_slice(&body);
        out
    }

    fn decoded(bytes: &[u8]) -> Vec<(u8, Vec<Vec<u8>>)> {
        let mut out = Vec::new();
        let mut at = 0usize;
        while at + 4 <= bytes.len() {
            let len =
                u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
                    as usize;
            let body = &bytes[at + 4..at + 4 + len];
            let kind = body[0];
            let mut fields = Vec::new();
            let mut p = 1usize;
            while p + 4 <= body.len() {
                let fl =
                    u32::from_le_bytes([body[p], body[p + 1], body[p + 2], body[p + 3]]) as usize;
                p += 4;
                fields.push(body[p..p + fl].to_vec());
                p += fl;
            }
            out.push((kind, fields));
            at += 4 + len;
        }
        out
    }

    fn started(host: &mut Mock) -> Nui {
        let mut n = Nui::new();
        n.init(host, "vimp.exe", false, 0, true);
        let files = BTreeMap::new();
        n.page(host, "res", "index.html", &files);
        host.logs.clear();
        host.calls.clear();
        host.sent_data.clear();
        n.out.clear();
        n.out_off = 0;
        n
    }

    fn connect(host: &mut Mock, n: &mut Nui) {
        host.accepted.push_back(200);
        let mut call = |_: &str, _: &str, _: &str, _: u32| {};
        n.poll(host, &mut call);
    }

    #[test]
    fn constants_and_numeric_parsers() {
        assert_eq!(TO_FILE, 1);
        assert_eq!(TO_PAGE, 2);
        assert_eq!(TO_DROP, 3);
        assert_eq!(TO_MESSAGE, 4);
        assert_eq!(TO_FOCUS, 5);
        assert_eq!(TO_REPLY, 6);
        assert_eq!(TO_PFILE, 7);
        assert_eq!(TO_PPAGE, 8);
        assert_eq!(TO_PDROP, 9);
        assert_eq!(FROM_CALL, 10);
        assert_eq!(FROM_HELLO, 11);
        assert_eq!(TO_PMESSAGE, 12);
        assert_eq!(FROM_LOG, 13);
        assert_eq!(TO_DEVTOOLS, 14);
        assert_eq!(FROM_SURFACE, 15);
        assert_eq!(TO_SURFACE_OFF, 16);
        assert_eq!(FROM_CONSOLE, 17);
        assert_eq!(FROM_GAME_VIEW, 18);
        assert_eq!(K_MAX_FRAME_BYTES, 67_108_864);
        assert_eq!(K_UI_PAGE_MARKER, "__vimp_ui_page");
        assert_eq!(
            K_DEVTOOLS_VARS,
            ["VIMP_NUI_DEVTOOLS", "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"]
        );
        assert_eq!(INVALID_SOCKET, -1);
        assert_eq!(STILL_ACTIVE, 259);
        assert_eq!(c_strtoul_32(b""), 0);
        assert_eq!(c_strtoul_32(b"  \t\n42xyz"), 42);
        assert_eq!(c_strtoul_32(b"+17"), 17);
        assert_eq!(c_strtoul_32(b"-1"), 0xFFFF_FFFF);
        assert_eq!(c_strtoul_32(b"-2"), 0xFFFF_FFFE);
        assert_eq!(c_strtoul_32(b"4294967295"), 0xFFFF_FFFF);
        assert_eq!(c_strtoul_32(b"4294967296"), 0xFFFF_FFFF);
        assert_eq!(c_strtoul_32(b"99999999999999999999"), 0xFFFF_FFFF);
        assert_eq!(c_strtoul_32(b"abc"), 0);
        assert_eq!(c_strtoul_32(b"-0"), 0);
        assert_eq!(c_strtoul_32(b"-4294967295"), 1);
        assert_eq!(c_atoi_32(b""), 0);
        assert_eq!(c_atoi_32(b"  -12x"), -12);
        assert_eq!(c_atoi_32(b"+9"), 9);
        assert_eq!(c_atoi_32(b"2"), 2);
        assert_eq!(c_atoi_32(b"x2"), 0);
        assert_eq!(c_atoi_32(b"2147483647"), i32::MAX);
        assert_eq!(c_atoi_32(b"2147483648"), i32::MAX);
        assert_eq!(c_atoi_32(b"-2147483648"), i32::MIN);
        assert_eq!(c_atoi_32(b"-99999999999"), i32::MIN);
    }

    #[test]
    fn frame_layout_and_take_field_rules() {
        let mut n = Nui::new();
        n.frame(TO_FILE, &[b"res", b"a.html", b"\x00\x01\xff"]);
        assert_eq!(n.out.len(), 4 + 1 + (4 + 3) + (4 + 6) + (4 + 3));
        let frames = decoded(&n.out);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].0, TO_FILE);
        assert_eq!(
            frames[0].1,
            vec![b"res".to_vec(), b"a.html".to_vec(), vec![0, 1, 255]]
        );
        n.out.clear();
        n.frame(TO_DEVTOOLS, &[]);
        assert_eq!(n.out, vec![1, 0, 0, 0, 14]);

        let full = frame_bytes(FROM_CALL, &[b"one", b"two"]);
        let body = &full[4..];
        let mut pos = 1usize;
        let mut out = b"old".to_vec();
        assert!(take_field(body, &mut pos, &mut out));
        assert_eq!(out, b"one");
        assert_eq!(pos, 1 + 4 + 3);
        assert!(take_field(body, &mut pos, &mut out));
        assert_eq!(out, b"two");
        assert_eq!(pos, body.len());
        assert!(!take_field(body, &mut pos, &mut out));
        assert_eq!(out, b"two");
        assert_eq!(pos, body.len());

        let too_long = [9u8, 0, 0, 0, b'x'];
        let mut p2 = 0usize;
        let mut o2 = b"keep".to_vec();
        assert!(!take_field(&too_long, &mut p2, &mut o2));
        assert_eq!(p2, 4);
        assert_eq!(o2, b"keep");
        let only3 = [1u8, 2, 3];
        let mut p3 = 0usize;
        assert!(!take_field(&only3, &mut p3, &mut o2));
        assert_eq!(p3, 0);
        assert_eq!(o2, b"keep");
        let zero = frame_bytes(FROM_CALL, &[b""]);
        let mut p4 = 1usize;
        let mut o4 = b"x".to_vec();
        assert!(take_field(&zero[4..], &mut p4, &mut o4));
        assert!(o4.is_empty());
        assert_eq!(p4, 5);
    }

    #[test]
    fn compact_rules() {
        let mut b = b"abcdefgh".to_vec();
        let mut off = 0usize;
        compact(&mut b, &mut off);
        assert_eq!(b, b"abcdefgh");
        let mut off = 3usize;
        compact(&mut b, &mut off);
        assert_eq!(b, b"abcdefgh");
        assert_eq!(off, 3);

        let mut b = b"abcdefgh".to_vec();
        let mut off = 8usize;
        compact(&mut b, &mut off);
        assert!(b.is_empty());
        assert_eq!(off, 0);
        let mut b = b"abcdefgh".to_vec();
        let mut off = 9usize;
        compact(&mut b, &mut off);
        assert!(b.is_empty());
        assert_eq!(off, 0);

        let make = |len: u32| -> Vec<u8> { (0..len).map(|i| (i & 0xff) as u8).collect() };
        let mut b = make(131_072);
        let mut off = 65_536usize;
        compact(&mut b, &mut off);
        assert_eq!(b.len(), 65_536);
        assert_eq!(b[0], 0);
        assert_eq!(off, 0);

        let mut b = make(131_072);
        let mut off = 65_535usize;
        compact(&mut b, &mut off);
        assert_eq!(b.len(), 131_072);
        assert_eq!(off, 65_535);

        let mut b = make(131_073);
        let mut off = 65_536usize;
        compact(&mut b, &mut off);
        assert_eq!(b.len(), 131_073);
        assert_eq!(off, 65_536);

        let mut b = vec![1u8; 3 << 20];
        let mut off = b.len();
        compact(&mut b, &mut off);
        assert!(b.is_empty());
        assert_eq!(off, 0);
        assert!(b.capacity() < (3 << 20));
    }

    #[test]
    fn sanitize_log_replaces_controls_and_caps() {
        assert_eq!(sanitize_log("a\x00b\x1fc\x7fd\te"), "a b c d e");
        assert_eq!(sanitize_log("plain text 123"), "plain text 123");
        let long = "x".repeat(600);
        let s = sanitize_log(&long);
        assert_eq!(s.len(), 512);
        assert_eq!(s, "x".repeat(512));
        let mix = format!("{}\x01tail", "y".repeat(511));
        let out = sanitize_log(&mix);
        assert_eq!(out.len(), 512);
        assert_eq!(&out[511..], " ");
        let full = format!("{}\x01", "z".repeat(512));
        assert_eq!(sanitize_log(&full), "z".repeat(512));
    }

    #[test]
    fn init_sets_surface_options_and_logs_in_game_mode() {
        let mut m = Mock::new();
        let mut n = Nui::new();
        n.init(&mut m, "vimp.exe", true, 2, true);
        assert_eq!(
            m.calls,
            vec!["set_cursor_mode:2", "set_draw_in_frame:true"]
        );
        assert_eq!(
            m.logs,
            vec!["nui: in-game pages: resource pages are drawn in the game's window once the page window can (frame: into the game's own frame)"]
        );
        assert!(!n.ingame());
        assert!(n.usable());
        assert!(!n.has_page("x"));

        let mut m = Mock::new();
        let mut n = Nui::new();
        n.init(&mut m, "other.exe", true, 1, false);
        assert_eq!(
            m.calls,
            vec!["set_cursor_mode:1", "set_draw_in_frame:false"]
        );
        assert_eq!(
            m.logs,
            vec!["nui: in-game pages: resource pages are drawn in the game's window once the page window can (overlay: in a window over the game)"]
        );

        let mut m = Mock::new();
        let mut n = Nui::new();
        n.init(&mut m, "other.exe", false, 1, false);
        assert_eq!(
            m.calls,
            vec!["set_cursor_mode:1", "set_draw_in_frame:false"]
        );
        assert!(m.logs.is_empty());
    }

    #[test]
    fn start_missing_exe_and_socket_failures() {
        let mut m = Mock::new();
        m.file_exists_result = false;
        let mut n = Nui::new();
        n.init(&mut m, "vimp.exe", false, 0, true);
        m.calls.clear();
        let files = BTreeMap::new();
        n.page(&mut m, "res", "index.html", &files);
        assert_eq!(m.calls, vec!["devtools_off", "file_exists:vimp.exe"]);
        assert_eq!(
            m.logs,
            vec!["nui: no vimp.exe to show resource pages (nui_host in vimp.ini, or VIMP_NUI_HOST); pages stay off"]
        );
        assert!(!n.usable());
        assert!(!n.has_page("res"));
        assert!(n.proc_handle.is_none());
        m.calls.clear();
        m.logs.clear();
        n.page(&mut m, "res", "index.html", &files);
        assert!(m.calls.is_empty());
        assert!(m.logs.is_empty());

        let cases: [(i64, i32, i32, Option<u16>, Vec<&str>); 4] = [
            (
                INVALID_SOCKET,
                0,
                0,
                Some(5555),
                vec![
                    "devtools_off",
                    "file_exists:vimp.exe",
                    "find_game_hwnd",
                    "socket_tcp",
                ],
            ),
            (
                100,
                -1,
                0,
                Some(5555),
                vec![
                    "devtools_off",
                    "file_exists:vimp.exe",
                    "find_game_hwnd",
                    "socket_tcp",
                    "bind_loopback:100",
                ],
            ),
            (
                100,
                0,
                -1,
                Some(5555),
                vec![
                    "devtools_off",
                    "file_exists:vimp.exe",
                    "find_game_hwnd",
                    "socket_tcp",
                    "bind_loopback:100",
                    "listen:100",
                ],
            ),
            (
                100,
                0,
                0,
                None,
                vec![
                    "devtools_off",
                    "file_exists:vimp.exe",
                    "find_game_hwnd",
                    "socket_tcp",
                    "bind_loopback:100",
                    "listen:100",
                    "listener_port:100",
                ],
            ),
        ];
        for (socket, bind, listen, port, expected) in cases {
            let mut m = Mock::new();
            m.socket_result = socket;
            m.bind_result = bind;
            m.listen_result = listen;
            m.port_result = port;
            let mut n = Nui::new();
            n.init(&mut m, "vimp.exe", false, 0, true);
            m.calls.clear();
            n.page(&mut m, "res", "index.html", &BTreeMap::new());
            assert_eq!(m.calls, expected);
            assert_eq!(
                m.logs,
                vec!["nui: cannot open a local port for the pages"]
            );
            assert!(!n.usable());
            assert!(n.proc_handle.is_none());
            assert_eq!(n.listen, socket);
        }
    }

    #[test]
    fn start_hides_devtools_env_restores_and_reports_process_failure() {
        let mut m = Mock::new();
        m.devtools_off_result = true;
        m.env.insert("VIMP_NUI_DEVTOOLS".to_string(), "1".to_string());
        m.env.insert(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS".to_string(),
            "--x".to_string(),
        );
        m.create_result = (false, 0, 0, 0);
        m.last_error = 5;
        let mut n = Nui::new();
        n.init(&mut m, "vimp.exe", false, 0, true);
        m.calls.clear();
        n.page(&mut m, "res", "index.html", &BTreeMap::new());
        let cmd = "\"vimp.exe\" nui --port 5555 --hwnd 4096 --pid 77";
        assert_eq!(
            m.calls,
            vec![
                "devtools_off".to_string(),
                "file_exists:vimp.exe".to_string(),
                "find_game_hwnd".to_string(),
                "socket_tcp".to_string(),
                "bind_loopback:100".to_string(),
                "listen:100".to_string(),
                "listener_port:100".to_string(),
                "set_nonblocking:100".to_string(),
                "current_pid".to_string(),
                "env:VIMP_NUI_DEVTOOLS".to_string(),
                "set_env:VIMP_NUI_DEVTOOLS=<null>".to_string(),
                "env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS".to_string(),
                "set_env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=<null>".to_string(),
                format!("create_process:{}", cmd),
                "last_error".to_string(),
                "set_env:VIMP_NUI_DEVTOOLS=1".to_string(),
                "set_env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--x".to_string(),
                "set_last_error:5".to_string(),
                "last_error".to_string(),
            ]
        );
        assert_eq!(
            m.env.get("VIMP_NUI_DEVTOOLS").map(|s| s.as_str()),
            Some("1")
        );
        assert_eq!(
            m.env
                .get("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS")
                .map(|s| s.as_str()),
            Some("--x")
        );
        assert_eq!(
            m.logs,
            vec![
                "nui: this server turns DevTools off (vimp_nui_devtools off): the page window starts without VIMP_NUI_DEVTOOLS and WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                "nui: cannot start vimp.exe (error 5); pages stay off",
            ]
        );
        assert!(!n.usable());
        assert!(n.proc_handle.is_none());
        assert_eq!(n.proc_id, 0);

        let mut m = Mock::new();
        m.devtools_off_result = true;
        m.env.insert("VIMP_NUI_DEVTOOLS".to_string(), "1".to_string());
        let mut n = Nui::new();
        n.init(&mut m, "vimp.exe", true, 0, false);
        m.logs.clear();
        m.calls.clear();
        n.page(&mut m, "res", "index.html", &BTreeMap::new());
        let cmd = "\"vimp.exe\" nui --port 5555 --hwnd 4096 --pid 77 --surface";
        assert_eq!(
            m.calls,
            vec![
                "devtools_off".to_string(),
                "file_exists:vimp.exe".to_string(),
                "find_game_hwnd".to_string(),
                "socket_tcp".to_string(),
                "bind_loopback:100".to_string(),
                "listen:100".to_string(),
                "listener_port:100".to_string(),
                "set_nonblocking:100".to_string(),
                "current_pid".to_string(),
                "env:VIMP_NUI_DEVTOOLS".to_string(),
                "set_env:VIMP_NUI_DEVTOOLS=<null>".to_string(),
                "env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS".to_string(),
                format!("create_process:{}", cmd),
                "last_error".to_string(),
                "set_env:VIMP_NUI_DEVTOOLS=1".to_string(),
                "set_last_error:0".to_string(),
                "close_handle:257".to_string(),
                "set_shown:true".to_string(),
            ]
        );
        assert_eq!(
            m.logs,
            vec![
                "nui: this server turns DevTools off (vimp_nui_devtools off): the page window starts without VIMP_NUI_DEVTOOLS and WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                "nui: started the page window: \"vimp.exe\" nui --port 5555 --hwnd 4096 --pid 77 --surface",
                "nui: page of res: index.html",
            ]
        );
        assert_eq!(n.proc_handle, Some(0x102));
        assert_eq!(n.proc_id, 4242);
        assert_eq!(n.listen, 100);
        assert_eq!(n.sock, INVALID_SOCKET);
        assert_eq!(
            m.env.get("VIMP_NUI_DEVTOOLS").map(|s| s.as_str()),
            Some("1")
        );
        assert!(!m.env.contains_key("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"));

        let mut m = Mock::new();
        m.env.insert("VIMP_NUI_DEVTOOLS".to_string(), "1".to_string());
        let mut n = Nui::new();
        n.init(&mut m, "vimp.exe", false, 0, true);
        m.calls.clear();
        n.page(&mut m, "res", "index.html", &BTreeMap::new());
        assert!(!m.calls.iter().any(|c| c.starts_with("set_env:")));
        assert_eq!(
            m.env.get("VIMP_NUI_DEVTOOLS").map(|s| s.as_str()),
            Some("1")
        );
        assert!(!m.logs.iter().any(|l| l.contains("DevTools")));
        assert_eq!(
            m.logs.last().map(|s| s.as_str()),
            Some("nui: page of res: index.html")
        );
    }

    #[test]
    fn page_filters_marker_and_lua_and_starts_only_once() {
        let mut m = Mock::new();
        let mut n = Nui::new();
        n.init(&mut m, "vimp.exe", false, 0, true);
        m.calls.clear();
        let mut files = BTreeMap::new();
        files.insert("__vimp_ui_page".to_string(), b"marker".to_vec());
        files.insert("client.lua".to_string(), vec![1]);
        files.insert(".lua".to_string(), vec![2]);
        files.insert("app.LUA".to_string(), vec![3]);
        files.insert("html/index.html".to_string(), vec![4, 5]);
        n.page(&mut m, "res", "html/index.html", &files);
        assert_eq!(
            m.calls
                .iter()
                .filter(|c| c.as_str() == "file_exists:vimp.exe")
                .count(),
            1
        );
        let frames = decoded(&n.out);
        assert_eq!(
            frames,
            vec![
                (
                    TO_FILE,
                    vec![b"res".to_vec(), b".lua".to_vec(), vec![2]]
                ),
                (
                    TO_FILE,
                    vec![b"res".to_vec(), b"app.LUA".to_vec(), vec![3]]
                ),
                (
                    TO_FILE,
                    vec![b"res".to_vec(), b"html/index.html".to_vec(), vec![4, 5]]
                ),
                (
                    TO_PAGE,
                    vec![b"res".to_vec(), b"html/index.html".to_vec()]
                ),
            ]
        );
        assert_eq!(
            m.logs,
            vec![
                "nui: started the page window: \"vimp.exe\" nui --port 5555 --hwnd 4096 --pid 77",
                "nui: page of res: html/index.html",
            ]
        );
        assert!(n.has_page("res"));
        assert!(n.ingame() == false);

        n.out.clear();
        m.logs.clear();
        n.page(&mut m, "res", "other.html", &BTreeMap::new());
        assert_eq!(
            m.calls
                .iter()
                .filter(|c| c.as_str() == "file_exists:vimp.exe")
                .count(),
            1
        );
        assert_eq!(
            decoded(&n.out),
            vec![(TO_PAGE, vec![b"res".to_vec(), b"other.html".to_vec()])]
        );
        assert_eq!(m.logs, vec!["nui: page of res: other.html"]);

        let mut m = Mock::new();
        m.socket_result = INVALID_SOCKET;
        let mut n = Nui::new();
        n.init(&mut m, "vimp.exe", false, 0, true);
        n.page(&mut m, "gone", "index.html", &files);
        assert!(!n.has_page("gone"));
        assert!(n.out.is_empty());
        assert!(!n.usable());
    }

    #[test]
    fn personal_page_drop_and_message_pending_limit() {
        let mut m = Mock::new();
        let mut n = started(&mut m);
        let mut files = BTreeMap::new();
        files.insert("__vimp_ui_page".to_string(), b"a".to_vec());
        files.insert("x.lua".to_string(), b"b".to_vec());
        n.personal_page(&mut m, "p1", "p.html", &files);
        assert!(n.has_personal());
        assert_eq!(
            m.logs.last().map(|s| s.as_str()),
            Some("nui: personal page p1: p.html")
        );
        assert_eq!(
            decoded(&n.out),
            vec![
                (
                    TO_PFILE,
                    vec![b"p1".to_vec(), b"__vimp_ui_page".to_vec(), b"a".to_vec()]
                ),
                (
                    TO_PFILE,
                    vec![b"p1".to_vec(), b"x.lua".to_vec(), b"b".to_vec()]
                ),
                (TO_PPAGE, vec![b"p1".to_vec(), b"p.html".to_vec()]),
            ]
        );
        n.out.clear();
        n.personal_message("p1", "{\"a\":1}");
        assert_eq!(
            decoded(&n.out),
            vec![(
                TO_PMESSAGE,
                vec![b"p1".to_vec(), b"{\"a\":1}".to_vec()]
            )]
        );
        n.out.clear();
        n.personal_message("missing", "x");
        assert!(n.out.is_empty());

        n.out = vec![0u8; (4usize << 20) + 1];
        n.out_off = 0;
        n.personal_message("p1", "x");
        assert_eq!(n.out.len(), (4usize << 20) + 1);
        n.out_off = 1;
        let before = n.out.len();
        n.personal_message("p1", "x");
        assert_eq!(n.out.len(), before + 16);
        assert_eq!(
            decoded(&n.out[before..]),
            vec![(TO_PMESSAGE, vec![b"p1".to_vec(), b"x".to_vec()])]
        );
        n.out.clear();
        n.out_off = 0;
        n.failed = true;
        n.personal_message("p1", "x");
        assert!(n.out.is_empty());
        n.failed = false;

        n.out.clear();
        n.personal_drop(&mut m, "nope");
        assert!(n.out.is_empty());
        assert!(n.has_personal());
        n.personal_drop(&mut m, "p1");
        assert_eq!(
            decoded(&n.out),
            vec![(TO_PDROP, vec![b"p1".to_vec()])]
        );
        assert!(!n.has_personal());
        assert!(n.has_page("res"));
        n.out.clear();
        n.personal_drop(&mut m, "p1");
        assert!(n.out.is_empty());
        assert!(!n.has_personal());
    }

    #[test]
    fn focus_keep_input_taken_rules_and_drop_focus_guard() {
        let mut m = Mock::new();
        let mut n = started(&mut m);
        n.focus(&mut m, "missing", true, true);
        assert!(n.out.is_empty());
        assert!(m.calls.is_empty());
        assert!(!n.focused());
        n.focus(&mut m, "res", false, false);
        assert!(n.out.is_empty());
        assert!(m.calls.is_empty());

        n.focus(&mut m, "res", true, false);
        assert_eq!(
            m.calls,
            vec!["allow_set_foreground:4242", "set_focus:1:0:0:res"]
        );
        assert_eq!(
            decoded(&n.out),
            vec![(
                TO_FOCUS,
                vec![
                    b"res".to_vec(),
                    b"1".to_vec(),
                    b"0".to_vec(),
                    b"0".to_vec()
                ]
            )]
        );
        assert!(n.focused());
        assert!(!n.keyboard_taken());
        assert!(!n.cursor_taken());
        assert!(!n.keeping_input());

        m.calls.clear();
        n.out.clear();
        n.keep_input(&mut m, "other", true);
        assert!(n.out.is_empty());
        assert!(m.calls.is_empty());
        n.keep_input(&mut m, "res", true);
        assert_eq!(
            m.calls,
            vec!["allow_set_foreground:4242", "set_focus:1:0:1:res"]
        );
        assert_eq!(
            decoded(&n.out),
            vec![(
                TO_FOCUS,
                vec![
                    b"res".to_vec(),
                    b"1".to_vec(),
                    b"0".to_vec(),
                    b"1".to_vec()
                ]
            )]
        );
        assert!(n.keeping_input());
        assert!(!n.keyboard_taken());
        assert!(!n.cursor_taken());

        m.calls.clear();
        n.out.clear();
        n.focus(&mut m, "res", false, true);
        assert_eq!(m.calls, vec!["set_focus:0:1:1:res"]);
        assert_eq!(
            decoded(&n.out),
            vec![(
                TO_FOCUS,
                vec![
                    b"res".to_vec(),
                    b"0".to_vec(),
                    b"1".to_vec(),
                    b"1".to_vec()
                ]
            )]
        );
        assert!(n.keeping_input());
        assert!(!n.cursor_taken());

        n.ingame = true;
        m.calls.clear();
        n.out.clear();
        n.focus(&mut m, "res", true, false);
        assert_eq!(m.calls, vec!["set_focus:1:0:1:res"]);
        assert_eq!(
            decoded(&n.out),
            vec![(
                TO_FOCUS,
                vec![
                    b"res".to_vec(),
                    b"1".to_vec(),
                    b"0".to_vec(),
                    b"1".to_vec()
                ]
            )]
        );
        assert!(!n.keyboard_taken());
        assert!(n.keeping_input());

        m.calls.clear();
        n.out.clear();
        n.keep_input(&mut m, "res", false);
        assert_eq!(m.calls, vec!["set_focus:1:0:0:res"]);
        assert_eq!(
            decoded(&n.out),
            vec![(
                TO_FOCUS,
                vec![
                    b"res".to_vec(),
                    b"1".to_vec(),
                    b"0".to_vec(),
                    b"0".to_vec()
                ]
            )]
        );
        assert!(n.keyboard_taken());
        assert!(!n.keeping_input());
        assert!(!n.cursor_taken());

        m.calls.clear();
        n.out.clear();
        n.focus(&mut m, "res", false, true);
        assert_eq!(m.calls, vec!["set_focus:0:1:0:res"]);
        assert!(n.cursor_taken());
        assert!(!n.keyboard_taken());

        m.calls.clear();
        n.out.clear();
        n.keep_input(&mut m, "res", true);
        assert_eq!(m.calls, vec!["set_focus:0:1:1:res"]);
        assert!(!n.cursor_taken());
        assert!(n.keeping_input());

        m.calls.clear();
        n.out.clear();
        n.focus(&mut m, "res", false, false);
        assert_eq!(m.calls, vec!["set_focus:0:0:0:res"]);
        assert_eq!(
            decoded(&n.out),
            vec![(
                TO_FOCUS,
                vec![
                    b"res".to_vec(),
                    b"0".to_vec(),
                    b"0".to_vec(),
                    b"0".to_vec()
                ]
            )]
        );
        assert!(!n.focused());
        assert!(!n.keeping_input());
        assert!(!n.cursor_taken());
        assert!(!n.keyboard_taken());

        n.ingame = false;
        n.keep_input(&mut m, "res", false);
        m.calls.clear();
        n.out.clear();
        n.focus(&mut m, "res", true, false);
        assert_eq!(
            m.calls,
            vec!["allow_set_foreground:4242", "set_focus:1:0:0:res"]
        );
        m.calls.clear();
        n.out.clear();
        n.drop(&mut m, "res");
        assert_eq!(decoded(&n.out), vec![(TO_DROP, vec![b"res".to_vec()])]);
        assert_eq!(m.calls, vec!["set_shown:false"]);
        assert!(!n.has_page("res"));
        assert!(n.focus_res.as_str() == "res");
        assert!(n.focused());
        assert!(n.kb);
        assert!(!n.cursor);
        m.calls.clear();
        n.out.clear();
        n.drop(&mut m, "res");
        assert!(m.calls.is_empty());
        assert!(n.out.is_empty());
    }

    #[test]
    fn message_reply_devtools_and_flush_gating() {
        let mut m = Mock::new();
        let mut n = Nui::new();
        n.init(&mut m, "vimp.exe", false, 0, true);
        m.calls.clear();
        assert!(!n.open_devtools());
        n.message("res", "{}");
        assert!(n.out.is_empty());
        n.reply(5, "x");
        assert_eq!(
            decoded(&n.out),
            vec![(TO_REPLY, vec![b"5".to_vec(), b"x".to_vec()])]
        );
        n.out.clear();
        n.flush(&mut m);
        assert!(m.calls.is_empty());
        n.failed = true;
        n.reply(6, "y");
        n.message("res", "{}");
        assert!(n.out.is_empty());

        let mut n = started(&mut m);
        n.message("missing", "{}");
        assert!(n.out.is_empty());
        n.message("res", "{\"k\":1}");
        assert_eq!(
            decoded(&n.out),
            vec![(
                TO_MESSAGE,
                vec![b"res".to_vec(), b"{\"k\":1}".to_vec()]
            )]
        );
        n.out.clear();
        n.reply(42, "ok");
        assert_eq!(
            decoded(&n.out),
            vec![(TO_REPLY, vec![b"42".to_vec(), b"ok".to_vec()])]
        );
        n.out.clear();
        assert!(n.open_devtools());
        assert_eq!(decoded(&n.out), vec![(TO_DEVTOOLS, vec![])]);

        n.out.clear();
        m.calls.clear();
        n.out = vec![1, 2, 3];
        n.flush(&mut m);
        assert!(m.calls.is_empty());
        assert_eq!(n.out, vec![1, 2, 3]);
        n.out.clear();

        connect(&mut m, &mut n);
        assert_eq!(n.sock, 200);
        assert!(n.usable());
        m.calls.clear();
        m.sent_data.clear();
        n.message("res", "hello");
        let expected = n.out.clone();
        assert_eq!(expected.len(), 21);
        n.flush(&mut m);
        assert_eq!(m.sent_data, vec![expected]);
        assert_eq!(m.calls, vec!["send:200:21"]);
        assert!(n.out.is_empty());
        assert_eq!(n.out_off, 0);

        n.failed = true;
        assert!(!n.open_devtools());
        n.out.clear();
        n.reply(1, "z");
        n.message("res", "{}");
        assert!(n.out.is_empty());
    }

    #[test]
    fn poll_accept_exit_before_connect_and_surface_extras() {
        let mut m = Mock::new();
        let mut n = Nui::new();
        n.init(&mut m, "vimp.exe", false, 0, true);
        m.calls.clear();
        let mut call = |_: &str, _: &str, _: &str, _: u32| {};
        n.poll(&mut m, &mut call);
        assert!(m.calls.is_empty());

        let mut n = started(&mut m);
        m.exit_codes.insert(0x102, 7);
        m.calls.clear();
        n.poll(&mut m, &mut call);
        assert_eq!(
            m.calls,
            vec![
                "exit_code:258".to_string(),
                "gameview_close".to_string(),
                "close_socket:100".to_string(),
                "close_handle:258".to_string(),
                "set_focus:0:0:0:".to_string(),
                "set_shown:false".to_string(),
            ]
        );
        assert_eq!(
            m.logs,
            vec!["nui: the page window ended (code 7) before it connected"]
        );
        assert!(!n.usable());
        assert!(n.proc_handle.is_none());
        assert_eq!(n.proc_id, 0);
        assert_eq!(n.listen, INVALID_SOCKET);
        assert_eq!(n.sock, INVALID_SOCKET);

        let mut m = Mock::new();
        let mut n = started(&mut m);
        m.exit_codes.insert(0x102, STILL_ACTIVE);
        m.calls.clear();
        n.poll(&mut m, &mut call);
        assert_eq!(m.calls, vec!["exit_code:258", "accept_socket:100"]);
        assert_eq!(n.sock, INVALID_SOCKET);
        assert_eq!(n.listen, 100);
        assert!(n.usable());

        let mut m = Mock::new();
        let mut n = started(&mut m);
        m.exit_codes.insert(0x102, STILL_ACTIVE);
        m.surface_logs = vec!["surf: one".to_string(), "surf: two".to_string()];
        m.accepted.push_back(200);
        m.calls.clear();
        n.poll(&mut m, &mut call);
        assert_eq!(
            m.calls,
            vec![
                "exit_code:258".to_string(),
                "accept_socket:100".to_string(),
                "set_nonblocking:200".to_string(),
                "set_nodelay:200:true".to_string(),
                "set_socket_bufs:200:1048576".to_string(),
                "close_socket:100".to_string(),
                "recv:200:16384".to_string(),
                "take_surface_log".to_string(),
            ]
        );
        assert_eq!(
            m.logs,
            vec![
                "nui: the page window connected",
                "surf: one",
                "surf: two"
            ]
        );
        assert_eq!(n.sock, 200);
        assert_eq!(n.listen, INVALID_SOCKET);
        assert_eq!(n.proc_handle, Some(0x102));
        assert!(n.usable());
    }

    #[test]
    fn send_queued_chunks_caps_would_block_and_failure_closes() {
        let mut m = Mock::new();
        let mut n = started(&mut m);
        n.sock = 300;
        n.listen = INVALID_SOCKET;
        n.out = vec![7u8; 2_500_000];
        n.out_off = 0;
        m.send_plan.push_back(SendOutcome::Sent(1 << 20));
        m.send_plan.push_back(SendOutcome::Sent(100));
        m.send_plan.push_back(SendOutcome::WouldBlock);
        let ok = n.send_queued(&mut m);
        assert!(ok);
        assert_eq!(m.sent_data.len(), 3);
        assert_eq!(m.sent_data[0].len(), 1 << 20);
        assert_eq!(m.sent_data[1].len(), 1 << 20);
        assert_eq!(m.sent_data[2].len(), 1 << 20);
        assert_eq!(n.out_off, (1 << 20) + 100);
        assert_eq!(
            m.calls,
            vec![
                format!("send:300:{}", 1 << 20),
                format!("send:300:{}", 1 << 20),
                format!("send:300:{}", 1 << 20),
            ]
        );

        let mut small_mock = Mock::new();
        let mut small = Nui::new();
        small.sock = 300;
        small.out = vec![1, 2, 3, 4, 5];
        small_mock.send_plan.push_back(SendOutcome::Sent(2));
        assert!(small.send_queued(&mut small_mock));
        assert_eq!(small_mock.sent_data.len(), 2);
        assert_eq!(small_mock.sent_data[0].len(), 5);
        assert_eq!(small_mock.sent_data[1].len(), 3);
        assert!(small.out.is_empty());
        assert_eq!(small.out_off, 0);

        m.send_plan.push_back(SendOutcome::Failed);
        m.calls.clear();
        m.sent_data.clear();
        n.out = vec![1, 2, 3, 4];
        n.out_off = 0;
        let ok = n.send_queued(&mut m);
        assert!(!ok);
        assert!(!n.usable());
        assert!(n.out.is_empty());
        assert!(n.proc_handle.is_none());
        assert_eq!(n.proc_id, 0);
        assert_eq!(n.sock, INVALID_SOCKET);
        assert_eq!(
            m.calls,
            vec![
                "send:300:4".to_string(),
                "gameview_close".to_string(),
                "close_socket:300".to_string(),
                "close_handle:258".to_string(),
                "set_focus:0:0:0:".to_string(),
                "set_shown:false".to_string(),
            ]
        );
        assert_eq!(
            m.logs.last().map(|s| s.as_str()),
            Some("nui: the page window went away (send)")
        );

        let mut m = Mock::new();
        let mut n = started(&mut m);
        n.sock = 300;
        n.listen = INVALID_SOCKET;
        n.out = vec![9];
        m.send_plan.push_back(SendOutcome::Sent(0));
        assert!(!n.send_queued(&mut m));
        assert!(!n.usable());
        assert_eq!(
            m.logs.last().map(|s| s.as_str()),
            Some("nui: the page window went away (send)")
        );
    }

    #[test]
    fn poll_recv_concatenates_frames_disconnect_and_oversized() {
        let mut m = Mock::new();
        let mut n = started(&mut m);
        connect(&mut m, &mut n);
        let mut call = |_: &str, _: &str, _: &str, _: u32| {};
        m.calls.clear();
        m.logs.clear();
        m.recv_caps.clear();

        let hello = frame_bytes(FROM_HELLO, &[]);
        m.recv_plan.push_back(RecvOutcome::Data(hello[..3].to_vec()));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert!(m.logs.is_empty());
        assert_eq!(n.in_buf, hello[..3].to_vec());
        assert_eq!(n.in_off, 0);
        assert_eq!(m.calls, vec!["recv:200:16384", "recv:200:16384", "take_surface_log"]);
        assert_eq!(m.recv_caps, vec![16384, 16384]);

        m.calls.clear();
        m.recv_plan.push_back(RecvOutcome::Data(hello[3..].to_vec()));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert_eq!(m.logs, vec!["nui: the page window is ready"]);
        assert!(n.in_buf.is_empty());
        assert_eq!(n.in_off, 0);

        m.logs.clear();
        let mut two = hello.clone();
        two.extend_from_slice(&hello);
        m.recv_plan.push_back(RecvOutcome::Data(two));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert_eq!(
            m.logs,
            vec![
                "nui: the page window is ready",
                "nui: the page window is ready"
            ]
        );

        let mut m = Mock::new();
        let mut n = started(&mut m);
        connect(&mut m, &mut n);
        m.logs.clear();
        m.calls.clear();
        m.recv_plan.push_back(RecvOutcome::Closed);
        n.poll(&mut m, &mut call);
        assert_eq!(m.logs, vec!["nui: the page window went away"]);
        assert!(!n.usable());
        assert!(n.proc_handle.is_none());
        assert_eq!(n.sock, INVALID_SOCKET);
        assert_eq!(
            m.calls,
            vec![
                "recv:200:16384".to_string(),
                "gameview_close".to_string(),
                "close_socket:200".to_string(),
                "close_handle:258".to_string(),
                "set_focus:0:0:0:".to_string(),
                "set_shown:false".to_string(),
            ]
        );

        let mut m = Mock::new();
        let mut n = started(&mut m);
        connect(&mut m, &mut n);
        m.logs.clear();
        m.recv_plan.push_back(RecvOutcome::Failed);
        n.poll(&mut m, &mut call);
        assert_eq!(m.logs, vec!["nui: the page window went away"]);
        assert!(!n.usable());

        let mut m = Mock::new();
        let mut n = started(&mut m);
        connect(&mut m, &mut n);
        m.logs.clear();
        m.calls.clear();
        m.recv_plan
            .push_back(RecvOutcome::Data((K_MAX_FRAME_BYTES + 1).to_le_bytes().to_vec()));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert_eq!(
            m.logs,
            vec!["nui: the page window sent an oversized frame"]
        );
        assert!(!n.usable());
        assert!(n.proc_handle.is_none());
        assert_eq!(n.sock, INVALID_SOCKET);
        assert_eq!(
            m.calls,
            vec![
                "recv:200:16384".to_string(),
                "recv:200:16384".to_string(),
                "gameview_close".to_string(),
                "close_socket:200".to_string(),
                "close_handle:258".to_string(),
                "set_focus:0:0:0:".to_string(),
                "set_shown:false".to_string(),
            ]
        );

        let mut m = Mock::new();
        let mut n = started(&mut m);
        connect(&mut m, &mut n);
        m.logs.clear();
        m.recv_plan.push_back(RecvOutcome::Data(Vec::new()));
        n.poll(&mut m, &mut call);
        assert_eq!(m.logs, vec!["nui: the page window went away"]);
        assert!(!n.usable());
    }

    #[test]
    fn from_call_fields_callback_and_trailing_partial_bytes() {
        let mut m = Mock::new();
        let mut n = started(&mut m);
        connect(&mut m, &mut n);
        m.calls.clear();
        m.logs.clear();
        let mut got: Vec<(String, String, String, u32)> = Vec::new();
        let mut call = |res: &str, name: &str, body: &str, id: u32| {
            got.push((res.to_string(), name.to_string(), body.to_string(), id));
        };
        let mut data = frame_bytes(
            FROM_CALL,
            &[b"resA", b"cb", b"{\"x\":1}", b"42"],
        );
        data.extend_from_slice(&frame_bytes(
            FROM_CALL,
            &[b"r", b"z", b"", b"  -1xyz"],
        ));
        data.extend_from_slice(&frame_bytes(
            FROM_CALL,
            &[b"r", b"z", b""],
        ));
        data.extend_from_slice(&[10, 0, 0, 0, 10, 1, 0, 0, 0, b'r', 99, 0, 0, 0]);
        data.extend_from_slice(&frame_bytes(FROM_HELLO, &[]));
        let zero = frame_bytes(FROM_CALL, &[b"", b"", b"", b""]);
        data.extend_from_slice(&zero);
        let processed_before_partial = data.len();
        data.extend_from_slice(&[7, 8]);
        let total = data.len();
        m.recv_plan.push_back(RecvOutcome::Data(data));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert_eq!(
            got,
            vec![
                ("resA".to_string(), "cb".to_string(), "{\"x\":1}".to_string(), 42),
                ("r".to_string(), "z".to_string(), String::new(), 0xFFFF_FFFF),
                (String::new(), String::new(), String::new(), 0),
            ]
        );
        assert_eq!(m.logs, vec!["nui: the page window is ready"]);
        assert!(n.usable());
        assert_eq!(n.in_buf.len(), total);
        assert_eq!(n.in_off, processed_before_partial);
        assert_eq!(&n.in_buf[processed_before_partial..], &[7, 8]);
        assert_eq!(m.calls.last().map(|s| s.as_str()), Some("take_surface_log"));
    }

    #[test]
    fn from_surface_parses_sizes_gates_on_wanted_and_reapplies_focus() {
        let mut m = Mock::new();
        let mut n = Nui::new();
        n.init(&mut m, "vimp.exe", true, 0, true);
        n.page(&mut m, "res", "index.html", &BTreeMap::new());
        n.focus(&mut m, "res", true, false);
        n.out.clear();
        n.out_off = 0;
        n.sock = 200;
        n.listen = INVALID_SOCKET;
        m.calls.clear();
        m.logs.clear();
        let mut call = |_: &str, _: &str, _: &str, _: u32| {};

        m.recv_plan.push_back(RecvOutcome::Data(frame_bytes(
            FROM_SURFACE,
            &[b"Sec1", b"800", b"600", b"FE", b"IN", b"IE"],
        )));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert_eq!(
            m.logs,
            vec!["nui: the page window draws off-screen: pages are drawn in the game's window"]
        );
        assert!(n.ingame());
        assert_eq!(
            m.calls,
            vec![
                "recv:200:16384".to_string(),
                "recv:200:16384".to_string(),
                "open:Sec1:800:600:FE:IN:IE".to_string(),
                "set_shown:true".to_string(),
                "set_focus:1:0:0:res".to_string(),
                "take_surface_log".to_string(),
                "surface_failed".to_string(),
            ]
        );

        m.calls.clear();
        m.recv_plan.push_back(RecvOutcome::Data(frame_bytes(
            FROM_SURFACE,
            &[b"Sec2", b" 640x", b"+480", b"F", b"I", b"E"],
        )));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert_eq!(m.logs.len(), 1);
        assert!(m.calls.contains(&"open:Sec2:640:480:F:I:E".to_string()));
        assert!(m.calls.contains(&"set_shown:true".to_string()));
        assert!(m.calls.contains(&"set_focus:1:0:0:res".to_string()));

        let bad_cases: Vec<Vec<&str>> = vec![
            vec!["Sec", "0", "10", "F", "I", "E"],
            vec!["Sec", "16385", "10", "F", "I", "E"],
            vec!["Sec", "10", "16385", "F", "I", "E"],
            vec!["Sec", "-1", "10", "F", "I", "E"],
            vec!["Sec", "abc", "10", "F", "I", "E"],
            vec!["Sec", "10", "10", "F", "I"],
        ];
        for bad in bad_cases {
            let fields: Vec<&[u8]> = bad.iter().map(|s| s.as_bytes()).collect();
            m.calls.clear();
            m.recv_plan
                .push_back(RecvOutcome::Data(frame_bytes(FROM_SURFACE, &fields)));
            m.recv_plan.push_back(RecvOutcome::WouldBlock);
            n.poll(&mut m, &mut call);
            assert!(!m.calls.iter().any(|c| c.starts_with("open:")));
            assert!(n.ingame());
            assert_eq!(m.logs.len(), 1);
        }

        let mut m = Mock::new();
        let mut n = started(&mut m);
        n.sock = 200;
        n.listen = INVALID_SOCKET;
        m.calls.clear();
        m.logs.clear();
        m.recv_plan.push_back(RecvOutcome::Data(frame_bytes(
            FROM_SURFACE,
            &[b"Sec", b"10", b"10", b"F", b"I", b"E"],
        )));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert!(!n.ingame());
        assert!(m.logs.is_empty());
        assert!(!m.calls.iter().any(|c| c.starts_with("open:")));
        assert!(!m.calls.iter().any(|c| c == "surface_failed"));
    }

    #[test]
    fn from_game_view_console_and_hello_handling() {
        let mut m = Mock::new();
        let mut n = Nui::new();
        n.init(&mut m, "vimp.exe", true, 0, true);
        n.page(&mut m, "res", "index.html", &BTreeMap::new());
        n.sock = 200;
        n.listen = INVALID_SOCKET;
        m.calls.clear();
        m.logs.clear();
        let mut call = |_: &str, _: &str, _: &str, _: u32| {};

        m.recv_plan
            .push_back(RecvOutcome::Data(frame_bytes(FROM_GAME_VIEW, &[])));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert!(m.calls.contains(&"gameview_open:4242".to_string()));
        assert!(m.logs.is_empty());

        m.gameview_open_result = false;
        m.calls.clear();
        m.recv_plan
            .push_back(RecvOutcome::Data(frame_bytes(FROM_GAME_VIEW, &[])));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert!(m.calls.contains(&"gameview_open:4242".to_string()));
        assert_eq!(
            m.logs,
            vec!["nui: cannot open the game view section"]
        );

        m.recv_plan
            .push_back(RecvOutcome::Data(frame_bytes(FROM_HELLO, &[])));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert_eq!(m.logs.last().map(|s| s.as_str()), Some("nui: the page window is ready"));

        m.calls.clear();
        m.recv_plan.push_back(RecvOutcome::Data(frame_bytes(
            FROM_CONSOLE,
            &[b"r\x01", b"2", b"hi\x02"],
        )));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert!(m.console.is_empty());
        assert!(!m.calls.iter().any(|c| c == "tick_ms"));

        n.on_console(true);
        m.tick = 3000;
        m.console.clear();
        m.calls.clear();
        let mut burst = Vec::new();
        for _ in 0..61 {
            burst.extend_from_slice(&frame_bytes(
                FROM_CONSOLE,
                &[b"r\x01x", b"2", b"hi\x02"],
            ));
        }
        m.recv_plan.push_back(RecvOutcome::Data(burst));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert_eq!(m.console.len(), 60);
        for entry in &m.console {
            assert_eq!(entry.0, "r x");
            assert_eq!(entry.1, 2);
            assert_eq!(entry.2, "hi\x02");
        }
        assert_eq!(m.calls.iter().filter(|c| c.as_str() == "tick_ms").count(), 61);

        m.console.clear();
        m.calls.clear();
        m.recv_plan.push_back(RecvOutcome::Data(frame_bytes(
            FROM_CONSOLE,
            &[b"a", b"1", b"t"],
        )));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert_eq!(m.console, vec![("a".to_string(), 1, "t".to_string())]);
        assert_eq!(m.calls.iter().filter(|c| c.as_str() == "tick_ms").count(), 1);

        m.tick = 5001;
        m.console.clear();
        let mut two = frame_bytes(FROM_CONSOLE, &[b"x", b"2", b"u"]);
        two.extend_from_slice(&frame_bytes(FROM_CONSOLE, &[b"y", b"1", b"v"]));
        m.recv_plan.push_back(RecvOutcome::Data(two));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert_eq!(m.console.len(), 2);
        assert_eq!(m.console[0], ("x".to_string(), 2, "u".to_string()));
        assert_eq!(m.console[1], ("y".to_string(), 1, "v".to_string()));
    }

    #[test]
    fn from_log_windows_errors_and_take_errors() {
        let mut m = Mock::new();
        let mut n = started(&mut m);
        n.sock = 200;
        n.listen = INVALID_SOCKET;
        m.tick = 3000;
        m.calls.clear();
        m.logs.clear();
        let mut call = |_: &str, _: &str, _: &str, _: u32| {};
        let mut burst = Vec::new();
        for _ in 0..13 {
            burst.extend_from_slice(&frame_bytes(FROM_LOG, &[b"r\x01", b"m\x02n"]));
        }
        m.recv_plan.push_back(RecvOutcome::Data(burst));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert_eq!(m.logs.len(), 12);
        assert!(m.logs.iter().all(|l| l == "nui: [r ] m n"));
        assert_eq!(m.calls.iter().filter(|c| c.as_str() == "tick_ms").count(), 13);
        assert!(n.take_errors().is_empty());

        m.tick = 5001;
        m.logs.clear();
        m.recv_plan.push_back(RecvOutcome::Data(frame_bytes(
            FROM_LOG,
            &[b"res\x01", b"first\nsecond", b"at line\nmore"],
        )));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert!(m.logs.is_empty());
        assert_eq!(
            n.take_errors(),
            vec![PageError {
                res: "res\x01".to_string(),
                text: "first\nat line\nmore".to_string(),
                line: "nui: [res ] first second".to_string(),
            }]
        );
        assert!(n.take_errors().is_empty());

        m.logs.clear();
        let mut drop_errors = Vec::new();
        for _ in 0..11 {
            drop_errors.extend_from_slice(&frame_bytes(FROM_LOG, &[b"a", b"b"]));
        }
        drop_errors.extend_from_slice(&frame_bytes(FROM_LOG, &[b"a", b"b", b"stack"]));
        m.recv_plan.push_back(RecvOutcome::Data(drop_errors));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert_eq!(m.logs.len(), 11);
        assert!(m.logs.iter().all(|l| l == "nui: [a] b"));
        assert!(n.take_errors().is_empty());

        m.tick = 9000;
        m.logs.clear();
        m.recv_plan.push_back(RecvOutcome::Data(frame_bytes(
            FROM_LOG,
            &[b"ok", b"one line", b"stk"],
        )));
        m.recv_plan.push_back(RecvOutcome::WouldBlock);
        n.poll(&mut m, &mut call);
        assert!(m.logs.is_empty());
        assert_eq!(
            n.take_errors(),
            vec![PageError {
                res: "ok".to_string(),
                text: "one line\nstk".to_string(),
                line: "nui: [ok] one line".to_string(),
            }]
        );
    }

    #[test]
    fn surface_failure_turns_off_in_game_and_refocuses() {
        let mut m = Mock::new();
        let mut n = Nui::new();
        n.init(&mut m, "vimp.exe", true, 0, true);
        n.page(&mut m, "res", "index.html", &BTreeMap::new());
        n.focus(&mut m, "res", true, false);
        assert!(n.focus_res.as_str() == "res");
        n.out.clear();
        n.out_off = 0;
        n.sock = 200;
        n.listen = INVALID_SOCKET;
        m.calls.clear();
        m.logs.clear();
        m.nuisurf_failed_reason = Some("looks dead".to_string());
        m.surface_logs = vec!["surf line".to_string()];
        let mut call = |_: &str, _: &str, _: &str, _: u32| {};
        n.poll(&mut m, &mut call);
        assert_eq!(
            m.calls,
            vec![
                "recv:200:16384".to_string(),
                "take_surface_log".to_string(),
                "surface_failed".to_string(),
                "gameview_close".to_string(),
                "set_shown:false".to_string(),
                "set_focus:0:0:0:".to_string(),
                "allow_set_foreground:4242".to_string(),
                "set_focus:1:0:0:res".to_string(),
            ]
        );
        assert_eq!(
            m.logs,
            vec![
                "surf line",
                "nui: in-game pages off: looks dead; pages are shown in the window over the game",
            ]
        );
        assert!(!n.ingame());
        assert!(!n.ingame_wanted);
        assert!(n.focus_res.as_str() == "res");
        assert!(n.focused());
        assert!(n.kb);
        assert!(!n.cursor);
        assert_eq!(
            decoded(&n.out),
            vec![
                (TO_SURFACE_OFF, vec![]),
                (
                    TO_FOCUS,
                    vec![
                        b"res".to_vec(),
                        b"1".to_vec(),
                        b"0".to_vec(),
                        b"0".to_vec()
                    ]
                ),
            ]
        );

        n.out.clear();
        n.out_off = 0;
        m.calls.clear();
        m.logs.clear();
        n.poll(&mut m, &mut call);
        assert_eq!(m.calls, vec!["recv:200:16384", "take_surface_log"]);
        assert!(m.logs.is_empty());
    }

    #[test]
    fn helper_focus_cursor_position_and_set_cursor_location() {
        let mut m = Mock::new();
        let mut n = started(&mut m);
        n.proc_id = 0;
        m.calls.clear();
        assert!(!n.helper_focused(&mut m));
        assert!(m.calls.is_empty());
        n.proc_id = 4242;
        m.foreground = 11;
        assert!(!n.helper_focused(&mut m));
        assert_eq!(m.calls, vec!["foreground_pid"]);
        m.calls.clear();
        m.foreground = 4242;
        assert!(n.helper_focused(&mut m));
        assert_eq!(m.calls, vec!["foreground_pid"]);

        m.calls.clear();
        n.ingame = true;
        m.nuisurf_cursor_result = (false, 0, 0);
        assert_eq!(n.cursor_position(&mut m), (false, 0, 0));
        assert_eq!(m.calls, vec!["surface_cursor_pos"]);
        m.calls.clear();
        m.nuisurf_cursor_result = (true, 12, 34);
        assert_eq!(n.cursor_position(&mut m), (true, 12, 34));

        n.ingame = false;
        m.calls.clear();
        m.cursor_pos = None;
        assert_eq!(n.cursor_position(&mut m), (false, 0, 0));
        assert_eq!(m.calls, vec!["get_cursor_pos"]);
        m.calls.clear();
        m.cursor_pos = Some((500, 600));
        m.game_hwnd = 0;
        assert_eq!(n.cursor_position(&mut m), (false, 0, 0));
        assert_eq!(m.calls, vec!["get_cursor_pos", "find_game_hwnd"]);
        m.calls.clear();
        m.game_hwnd = 4096;
        m.screen_to_client_result = None;
        assert_eq!(n.cursor_position(&mut m), (false, 0, 0));
        assert_eq!(
            m.calls,
            vec![
                "get_cursor_pos",
                "find_game_hwnd",
                "screen_to_client:4096:500:600"
            ]
        );
        m.calls.clear();
        m.screen_to_client_result = Some((10, 20));
        assert_eq!(n.cursor_position(&mut m), (true, 10, 20));

        n.ingame = true;
        m.calls.clear();
        m.foreground = 77;
        m.current_pid_value = 77;
        m.nuisurf_place_result = true;
        assert!(n.set_cursor_location(&mut m, -1.0, 2.0));
        assert_eq!(
            m.calls,
            vec!["foreground_pid", "current_pid", "place_cursor:-1:2"]
        );
        m.calls.clear();
        m.foreground = 22;
        assert!(!n.set_cursor_location(&mut m, 0.25, 0.5));
        assert_eq!(m.calls, vec!["foreground_pid", "current_pid"]);

        n.ingame = false;
        m.calls.clear();
        m.foreground = 999;
        m.current_pid_value = 77;
        n.proc_id = 4242;
        assert!(!n.set_cursor_location(&mut m, 0.5, 0.5));
        assert_eq!(m.calls, vec!["foreground_pid", "current_pid"]);
        m.calls.clear();
        m.foreground = 77;
        m.game_hwnd = 0;
        assert!(!n.set_cursor_location(&mut m, 0.5, 0.5));
        assert_eq!(
            m.calls,
            vec!["foreground_pid", "current_pid", "find_game_hwnd"]
        );
        m.calls.clear();
        m.game_hwnd = 4096;
        m.client_size_result = None;
        assert!(!n.set_cursor_location(&mut m, 0.5, 0.5));
        assert_eq!(
            m.calls,
            vec![
                "foreground_pid",
                "current_pid",
                "find_game_hwnd",
                "client_size:4096"
            ]
        );
        m.calls.clear();
        m.client_size_result = Some((0, 100));
        assert!(!n.set_cursor_location(&mut m, 0.5, 0.5));
        assert_eq!(
            m.calls,
            vec![
                "foreground_pid",
                "current_pid",
                "find_game_hwnd",
                "client_size:4096"
            ]
        );
        m.calls.clear();
        m.client_size_result = Some((100, -2));
        assert!(!n.set_cursor_location(&mut m, 0.5, 0.5));
        m.calls.clear();
        m.client_size_result = Some((200, 100));
        m.client_to_screen_result = None;
        assert!(!n.set_cursor_location(&mut m, 0.5, 0.5));
        assert_eq!(
            m.calls,
            vec![
                "foreground_pid",
                "current_pid",
                "find_game_hwnd",
                "client_size:4096",
                "client_to_screen:4096:100:50"
            ]
        );
        m.calls.clear();
        m.client_to_screen_result = Some((1000, 2000));
        m.set_cursor_pos_result = false;
        assert!(!n.set_cursor_location(&mut m, 2.0, -1.0));
        assert_eq!(
            m.calls,
            vec![
                "foreground_pid",
                "current_pid",
                "find_game_hwnd",
                "client_size:4096",
                "client_to_screen:4096:200:0",
                "set_cursor_pos:1000:2000"
            ]
        );
        m.calls.clear();
        m.set_cursor_pos_result = true;
        assert!(n.set_cursor_location(&mut m, 0.25, 0.5));
        assert_eq!(
            m.calls,
            vec![
                "foreground_pid",
                "current_pid",
                "find_game_hwnd",
                "client_size:4096",
                "client_to_screen:4096:50:50",
                "set_cursor_pos:1000:2000"
            ]
        );
        m.calls.clear();
        m.foreground = 4242;
        m.client_size_result = None;
        assert!(!n.set_cursor_location(&mut m, 0.5, 0.5));
        assert_eq!(
            m.calls,
            vec![
                "foreground_pid",
                "current_pid",
                "find_game_hwnd",
                "client_size:4096"
            ]
        );
    }

    #[test]
    fn reset_keeps_named_page_and_personal_clears_maps_and_errors() {
        let mut m = Mock::new();
        let mut n = Nui::new();
        n.init(&mut m, "vimp.exe", false, 0, true);
        for name in ["a", "b", "c"] {
            let mut files = BTreeMap::new();
            files.insert("index.html".to_string(), b"x".to_vec());
            n.page(&mut m, name, "index.html", &files);
        }
        n.personal_page(&mut m, "p1", "p.html", &BTreeMap::new());
        n.focus(&mut m, "b", true, false);
        n.keep_input.insert("a".to_string(), true);
        n.keep_input.insert("b".to_string(), true);
        n.keep_input.insert("c".to_string(), true);
        n.errors.push(PageError {
            res: "e".to_string(),
            text: "t".to_string(),
            line: "l".to_string(),
        });
        m.calls.clear();
        m.logs.clear();
        n.out.clear();
        n.out_off = 0;
        n.reset(&mut m, "b");
        assert!(n.has_page("b"));
        assert!(!n.has_page("a"));
        assert!(!n.has_page("c"));
        assert!(n.has_personal());
        assert!(n.keep_input.is_empty());
        assert!(n.take_errors().is_empty());
        assert!(n.focused());
        assert!(n.focus_res.as_str() == "b");
        assert_eq!(
            decoded(&n.out),
            vec![
                (TO_DROP, vec![b"a".to_vec()]),
                (TO_DROP, vec![b"c".to_vec()]),
            ]
        );
        assert_eq!(m.calls, vec!["set_shown:true", "set_shown:true"]);
        assert!(m.logs.is_empty());

        m.calls.clear();
        n.out.clear();
        n.out_off = 0;
        n.reset(&mut m, "");
        assert!(!n.has_page("b"));
        assert!(n.pages.is_empty());
        assert!(n.has_personal());
        assert_eq!(decoded(&n.out), vec![(TO_DROP, vec![b"b".to_vec()])]);
        assert_eq!(m.calls, vec!["set_shown:true"]);
        assert!(n.focus_res.as_str() == "b");
    }

    #[test]
    fn shutdown_stops_surface_and_terminates_helper_without_clearing_pages() {
        let mut m = Mock::new();
        let mut n = started(&mut m);
        n.personal.insert("p1".to_string());
        n.sock = 300;
        n.listen = 100;
        m.calls.clear();
        n.shutdown(&mut m);
        assert_eq!(
            m.calls,
            vec![
                "gameview_close".to_string(),
                "surface_stop".to_string(),
                "close_socket:300".to_string(),
                "close_socket:100".to_string(),
                "terminate_process:258".to_string(),
                "close_handle:258".to_string(),
            ]
        );
        assert_eq!(n.sock, INVALID_SOCKET);
        assert_eq!(n.listen, INVALID_SOCKET);
        assert!(n.proc_handle.is_none());
        assert_eq!(n.proc_id, 0);
        assert!(n.has_page("res"));
        assert!(n.usable());
        assert!(n.has_personal());

        m.calls.clear();
        n.shutdown(&mut m);
        assert_eq!(m.calls, vec!["gameview_close", "surface_stop"]);

        let mut m = Mock::new();
        let mut n = started(&mut m);
        m.calls.clear();
        n.shutdown(&mut m);
        assert_eq!(
            m.calls,
            vec![
                "gameview_close".to_string(),
                "surface_stop".to_string(),
                "close_socket:100".to_string(),
                "terminate_process:258".to_string(),
                "close_handle:258".to_string(),
            ]
        );
    }

    #[test]
    fn poll_send_failure_returns_before_recv() {
        let mut m = Mock::new();
        let mut n = started(&mut m);
        connect(&mut m, &mut n);
        m.calls.clear();
        m.logs.clear();
        m.recv_caps.clear();
        m.recv_plan.push_back(RecvOutcome::Data(frame_bytes(FROM_HELLO, &[])));
        n.out = vec![1, 2, 3];
        n.out_off = 0;
        m.send_plan.push_back(SendOutcome::Failed);
        let mut call = |_: &str, _: &str, _: &str, _: u32| {};
        n.poll(&mut m, &mut call);
        assert_eq!(
            m.calls,
            vec![
                "send:200:3".to_string(),
                "gameview_close".to_string(),
                "close_socket:200".to_string(),
                "close_handle:258".to_string(),
                "set_focus:0:0:0:".to_string(),
                "set_shown:false".to_string(),
            ]
        );
        assert_eq!(
            m.logs,
            vec!["nui: the page window went away (send)"]
        );
        assert!(m.recv_caps.is_empty());
        assert_eq!(m.recv_plan.len(), 1);
        assert!(n.in_buf.is_empty());
        assert!(n.proc_handle.is_none());
        assert_eq!(n.sock, INVALID_SOCKET);
        assert!(!n.usable());
    }

    #[test]
    fn start_command_truncates_at_1023_bytes() {
        let mut m = Mock::new();
        let mut n = Nui::new();
        let long_exe = "x".repeat(1100);
        n.init(&mut m, &long_exe, false, 0, true);
        m.calls.clear();
        n.page(&mut m, "res", "index.html", &BTreeMap::new());
        let call = m
            .calls
            .iter()
            .find(|c| c.starts_with("create_process:"))
            .unwrap();
        let cmd = call.strip_prefix("create_process:").unwrap();
        assert_eq!(cmd.len(), 1023);
        assert_eq!(&cmd[..1], "\"");
        assert!(cmd[1..].chars().all(|c| c == 'x'));
        let expected = format!("nui: started the page window: {}", cmd);
        assert!(m.logs.iter().any(|l| l == &expected));
    }
}
