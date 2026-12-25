use crate::chatcmd::{self, Route, ServerChat, Where};
use std::collections::{BTreeMap, VecDeque};

pub const K_AQUA: u32 = 0x27D3_C3FF;
pub const K_SUNSET: u32 = 0xFF9A_4DFF;
pub const K_MIST: u32 = 0xA99F_C2FF;
pub const K_OK: u32 = 0x3EE0_A1FF;
pub const K_WARN: u32 = 0xFFC2_47FF;
pub const K_DANGER: u32 = 0xFF5A_3CFF;
pub const K_ENTITY_PLAYER: u8 = 1;
pub const K_MIRROR_ID: u16 = 0xFFFF;
pub const K_KIND_EVENT: u8 = 2;
pub const K_KIND_CHAT: u8 = 8;
pub const K_CHAT_QUEUE_MAX: usize = 32;
pub const K_DEG_PER_RAD: f32 = 57.29578;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatRemote {
    pub kind: u8,
    pub name: String,
    pub spawned: bool,
    pub ped: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TimeAsk {
    pub on: bool,
    pub h: i32,
    pub m: i32,
    pub at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatCmds {
    pub time: TimeAsk,
    pub queue: VecDeque<String>,
}

impl ChatCmds {
    pub fn new() -> ChatCmds {
        ChatCmds::default()
    }
}

pub trait Host {
    fn log(&mut self, line: String);
    fn chat_note(&mut self, tag: &str, text: &str, colour: u32);
    fn now_ms(&mut self) -> u64;
    fn server_chat(&mut self) -> ServerChat;
    fn set_srv_chat_at(&mut self, now: u64);
    fn ask_server_version(&mut self, listing: bool);
    fn roster(&mut self) -> BTreeMap<u16, String>;
    fn roster_on(&mut self) -> bool;
    fn remote(&mut self, id: u16) -> Option<ChatRemote>;
    fn remotes(&mut self) -> Vec<(u16, ChatRemote)>;
    fn my_id(&mut self) -> i32;
    fn my_name(&mut self) -> String;
    fn server_name(&mut self) -> String;
    fn me_valid(&mut self, me: u64) -> bool;
    fn player_ped(&mut self) -> u64;
    fn entity_exists(&mut self, e: u64) -> bool;
    fn entity_coords(&mut self, e: u64) -> [f32; 3];
    fn entity_heading(&mut self, e: u64) -> f32;
    fn render_time(&mut self, id: u16, now: u64) -> u32;
    fn pose_at(&mut self, id: u16, t: u32) -> Option<[f32; 3]>;
    fn clock_hours(&mut self) -> i32;
    fn clock_minutes(&mut self) -> i32;
    fn set_clock_time(&mut self, h: i32, m: i32, s: i32, pause: bool);
    fn set_clipboard(&mut self, text: &str) -> bool;
    fn is_entity_dead(&mut self, e: u64) -> bool;
    fn set_entity_health(&mut self, e: u64, health: i32, source: u64, a: bool, b: bool);
    fn clear_chat(&mut self);
    fn rtt_ms(&mut self) -> i32;
    fn clock_have(&mut self) -> bool;
    fn fps(&mut self) -> i32;
    fn fps_shown(&mut self) -> bool;
    fn set_fps_shown(&mut self, shown: bool);
    fn scripts_command(&mut self, line: &str) -> bool;
    fn send_blob(&mut self, kind: u8, body: Vec<u8>);
}

pub fn note<H: Host>(host: &mut H, tag: &str, s: &str, colour: u32) {
    host.log(format!("chat: [{}] {}", tag, s));
    host.chat_note(tag, s, colour);
}

pub fn join_names(v: &[String]) -> String {
    let mut s = String::new();
    for n in v {
        if s.is_empty() {
            s.push('/');
        } else {
            s.push_str("  /");
        }
        s.push_str(n);
    }
    s
}

pub fn ping_colour(ms: i32) -> u32 {
    if ms < 80 {
        K_OK
    } else if ms < 160 {
        K_WARN
    } else {
        K_DANGER
    }
}

pub fn metres(m: f32) -> String {
    if m < 1000.0 {
        format!("{:.0} m", m)
    } else {
        format!("{:.1} km", m / 1000.0)
    }
}

pub fn help<H: Host>(host: &mut H, line: &str, srv: &ServerChat) {
    let a = chatcmd::args(line);
    if !a.is_empty() {
        let mut w = chatcmd::lower(&a[0]);
        if w.starts_with('/') {
            w.remove(0);
        }
        let s = chatcmd::find(&w);
        let server = chatcmd::has(&srv.commands, &w);
        if s.is_none() && !server {
            note(
                host,
                "help",
                &format!("no command /{} here: /help lists them", w),
                K_WARN,
            );
            return;
        }
        let use_str = match s {
            Some(spec) if !spec.args.is_empty() => format!("/{} {}", w, spec.args),
            _ => format!("/{}", w),
        };
        let what = match s {
            Some(spec) => spec.what,
            None => "a command of the server",
        };
        note(
            host,
            "help",
            &format!(
                "{} \u{00B7} {}{}",
                use_str,
                what,
                if server { " (the server's)" } else { "" }
            ),
            K_AQUA,
        );
        return;
    }
    let mut ours = Vec::new();
    let mut tests = Vec::new();
    for s in chatcmd::specs() {
        if s.where_ == Where::Local && !chatcmd::has(&srv.commands, s.name) {
            ours.push(s.name.to_string());
        }
        if s.where_ == Where::Debug {
            tests.push(s.name.to_string());
        }
    }
    note(host, "help", &format!("Yours: {}", join_names(&ours)), K_AQUA);
    if srv.listed {
        let text = if srv.commands.is_empty() {
            "This server has no commands of its own.".to_string()
        } else {
            format!("Server: {}", join_names(&srv.commands))
        };
        note(host, "help", &text, K_SUNSET);
    } else {
        note(
            host,
            "help",
            "This server does not list its commands (an older one): /passive /pvp /team if it has them.",
            K_SUNSET,
        );
    }
    let test_suffix = if tests.is_empty() {
        String::new()
    } else {
        format!(": {}", join_names(&tests))
    };
    note(
        host,
        "help",
        &format!(
            "F8: the console (debug, resmon, the test commands{})",
            test_suffix
        ),
        K_MIST,
    );
    note(
        host,
        "help",
        "/help <command>: how to use it. Tab completes, Up/Down: lines sent, Shift selects, Ctrl+C/X/V/A, PgUp/PgDn scroll, Ctrl+Up/Down pick a line to copy.",
        K_AQUA,
    );
    let now = host.now_ms();
    host.set_srv_chat_at(now);
    host.ask_server_version(false);
}

pub fn players<H: Host>(host: &mut H) -> BTreeMap<u16, String> {
    let mut all = host.roster();
    for (id, rm) in host.remotes() {
        if rm.kind == K_ENTITY_PLAYER && id != K_MIRROR_ID && !rm.name.is_empty() {
            all.insert(id, rm.name);
        }
    }
    let my_id = host.my_id();
    if my_id >= 0 {
        let name = host.my_name();
        all.insert(my_id as u16, name);
    }
    all
}

pub fn player_pos<H: Host>(host: &mut H, id: u16, now: u64) -> Option<[f32; 3]> {
    let rm = host.remote(id)?;
    if rm.spawned && host.entity_exists(rm.ped) {
        return Some(host.entity_coords(rm.ped));
    }
    let rt = host.render_time(id, now);
    host.pose_at(id, rt)
}

pub fn dist_to<H: Host>(host: &mut H, me: u64, at: [f32; 3]) -> f32 {
    let m = host.entity_coords(me);
    let dx = at[0] - m[0];
    let dy = at[1] - m[1];
    let dz = at[2] - m[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

pub fn players_list<H: Host>(host: &mut H, me: u64, now: u64) {
    let all = players(host);
    let me_valid = host.me_valid(me);
    let my_id = host.my_id();
    let mut parts = Vec::new();
    for (id, name) in &all {
        let mut s = format!("#{} {}", id, name);
        if i32::from(*id) == my_id {
            s.push_str(" (you)");
        } else if me_valid {
            match player_pos(host, *id, now) {
                Some(at) => {
                    let d = dist_to(host, me, at);
                    s.push(' ');
                    s.push_str(&metres(d));
                }
                None => s.push_str(" (far)"),
            }
        } else {
            s.push_str(" (far)");
        }
        parts.push(s);
    }
    let roster_on = host.roster_on();
    note(
        host,
        "players",
        &format!(
            "{} {}{}",
            all.len(),
            if all.len() == 1 { "player" } else { "players" },
            if roster_on {
                " in the server"
            } else {
                " in the server (in range: this server does not send its list)"
            }
        ),
        K_AQUA,
    );
    let mut i = 0;
    while i < parts.len() {
        let mut l = String::new();
        let mut j = i;
        while j < parts.len() && j < i + 6 {
            if !l.is_empty() {
                l.push_str(" \u{00B7} ");
            }
            l.push_str(&parts[j]);
            j += 1;
        }
        note(host, "players", &l, K_MIST);
        i += 6;
    }
}

pub fn time_cmd<H: Host>(host: &mut H, cmd: &mut ChatCmds, line: &str, now: u64) {
    let h = host.clock_hours();
    let m = host.clock_minutes();
    let a = chatcmd::args(line);
    if a.is_empty() {
        note(
            host,
            "time",
            &format!(
                "{:02}:{:02} in your game (/time 14:30, day or night sets it, only for you)",
                h, m
            ),
            K_AQUA,
        );
        return;
    }
    let (nh, nm) = match chatcmd::clock(&a[0]) {
        Some(v) => v,
        None => {
            note(
                host,
                "time",
                "/time <hh[:mm]> or day, night, dawn, dusk",
                K_WARN,
            );
            return;
        }
    };
    host.set_clock_time(nh, nm, 0, false);
    cmd.time = TimeAsk {
        on: true,
        h: nh,
        m: nm,
        at: now.wrapping_add(500),
    };
    note(
        host,
        "time",
        &format!(
            "{:02}:{:02} -> {:02}:{:02}, only in your game",
            h, m, nh, nm
        ),
        K_AQUA,
    );
}

pub fn time_step<H: Host>(host: &mut H, cmd: &mut ChatCmds, now: u64) {
    if !cmd.time.on || now < cmd.time.at {
        return;
    }
    cmd.time.on = false;
    let h = host.clock_hours();
    let m = host.clock_minutes();
    let diff = ((h * 60 + m) - (cmd.time.h * 60 + cmd.time.m)).abs();
    host.log(format!(
        "time: asked {:02}:{:02}, the clock says {:02}:{:02}",
        cmd.time.h, cmd.time.m, h, m
    ));
    if diff > 30 && diff < 24 * 60 - 30 {
        note(
            host,
            "time",
            &format!(
                "the game kept its own clock ({}:{:02})",
                h, m
            ),
            K_WARN,
        );
    }
}

pub fn run<H: Host>(
    host: &mut H,
    cmd: &mut ChatCmds,
    w: &str,
    line: &str,
    srv: &ServerChat,
    now: u64,
) -> bool {
    let me = host.player_ped();
    if w == "help" {
        help(host, line, srv);
    } else if w == "clear" {
        host.clear_chat();
    } else if w == "players" {
        players_list(host, me, now);
    } else if w == "id" {
        let my_id = host.my_id();
        let name = host.my_name();
        let server = host.server_name();
        note(
            host,
            "id",
            &format!("you are #{} {} on {}", my_id, name, server),
            K_AQUA,
        );
    } else if w == "pos" {
        if !host.me_valid(me) {
            note(host, "pos", "no character of yours yet", K_WARN);
            return true;
        }
        let at = host.entity_coords(me);
        let mut deg = host.entity_heading(me) * K_DEG_PER_RAD;
        deg = (deg % 360.0 + 360.0) % 360.0;
        let xyz = format!("{:.1} {:.1} {:.1}", at[0], at[1], at[2]);
        let copied = host.set_clipboard(&xyz);
        note(
            host,
            "pos",
            &format!(
                "{} \u{00B7} heading {:.0}{}",
                xyz,
                deg,
                if copied { " (copied)" } else { "" }
            ),
            K_AQUA,
        );
    } else if w == "time" {
        time_cmd(host, cmd, line, now);
    } else if w == "kill" {
        if !host.me_valid(me) || host.is_entity_dead(me) {
            note(host, "kill", "nothing to do", K_WARN);
            return true;
        }
        host.set_entity_health(me, 0, 0, true, true);
        note(host, "kill", "down", K_DANGER);
    } else if w == "ping" {
        let rtt = host.rtt_ms();
        let server = host.server_name();
        let have = host.clock_have();
        let text = format!(
            "{} ms to {}{}",
            rtt,
            server,
            if have { "" } else { " (not measured yet)" }
        );
        note(host, "ping", &text, ping_colour(rtt));
    } else if w == "fps" {
        let shown = !host.fps_shown();
        host.set_fps_shown(shown);
        let fps = host.fps();
        let ms = if fps != 0 { 1000.0 / f64::from(fps) } else { 0.0 };
        let text = format!(
            "{} frames a second ({:.1} ms each) \u{00B7} counter {}",
            fps,
            ms,
            if shown {
                "on, top centre (/fps again: off)"
            } else {
                "off"
            }
        );
        note(host, "fps", &text, K_AQUA);
    } else {
        return false;
    }
    true
}

pub fn line<H: Host>(host: &mut H, cmd: &mut ChatCmds, l: &str, now: u64) -> bool {
    let w = chatcmd::word(l);
    if w.is_empty() {
        return false;
    }
    let srv = host.server_chat();
    if w == "me" && chatcmd::me_action(l).is_empty() {
        let name = host.my_name();
        note(
            host,
            "me",
            &format!("/me <what you do>: * {} waves", name),
            K_WARN,
        );
        return true;
    }
    if let Some(t) = chatcmd::find(&w) {
        if t.where_ == Where::Debug && !chatcmd::has(&srv.commands, &w) {
            note(
                host,
                "chat",
                &format!(
                    "/{} is in the F8 console now (with debug on: debug 1 there)",
                    w
                ),
                K_WARN,
            );
            return true;
        }
    }
    if w == "help" {
        help(host, l, &srv);
        return !chatcmd::has(&srv.commands, "help");
    }
    let r = chatcmd::route(&w, &srv);
    if r != Route::RunHere && host.scripts_command(l) {
        return true;
    }
    match r {
        Route::RunHere => run(host, cmd, &w, l, &srv, now),
        Route::ToServer => false,
        Route::ToFallback => {
            host.send_blob(K_KIND_EVENT, chatcmd::fallback_request(l));
            true
        }
        Route::Unknown => {
            note(
                host,
                "chat",
                &format!("no command /{} here or on this server: /help lists them", w),
                K_WARN,
            );
            true
        }
    }
}

pub fn step<H: Host>(host: &mut H, cmd: &mut ChatCmds, _me: u64, now: u64) {
    time_step(host, cmd, now);
}

pub fn send_chat(cmd: &mut ChatCmds, line: String) {
    if cmd.queue.len() < K_CHAT_QUEUE_MAX {
        cmd.queue.push_back(line);
    }
}

pub fn chat_queue_step<H: Host>(host: &mut H, cmd: &mut ChatCmds) {
    let q: Vec<String> = cmd.queue.drain(..).collect();
    for l in q {
        let now = host.now_ms();
        run_chat_line(host, cmd, &l, now);
    }
}

pub fn run_chat_line<H: Host>(host: &mut H, cmd: &mut ChatCmds, l: &str, now: u64) {
    if line(host, cmd, l, now) {
        return;
    }
    host.send_blob(K_KIND_CHAT, l.as_bytes().to_vec());
    host.log(format!("chat: sent {} bytes", l.len()));
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        logs: Vec<String>,
        notes: Vec<(String, String, u32)>,
        now: u64,
        srv: ServerChat,
        srv_chat_at: u64,
        ask_calls: Vec<bool>,
        roster: BTreeMap<u16, String>,
        roster_on: bool,
        remotes: BTreeMap<u16, ChatRemote>,
        my_id: i32,
        my_name: String,
        server: String,
        me_valid: bool,
        me: u64,
        coords: BTreeMap<u64, [f32; 3]>,
        heading: f32,
        render_t: BTreeMap<(u16, u64), u32>,
        poses: BTreeMap<u16, Option<[f32; 3]>>,
        hours: i32,
        minutes: i32,
        set_clock: Vec<(i32, i32, i32, bool)>,
        clipboard_ok: bool,
        clipboard: Vec<String>,
        dead: bool,
        health: Vec<(u64, i32, u64, bool, bool)>,
        cleared: i32,
        rtt: i32,
        clock_have: bool,
        fps: i32,
        fps_shown: bool,
        fps_shown_sets: Vec<bool>,
        script_cmd: bool,
        script_calls: Vec<String>,
        blobs: Vec<(u8, Vec<u8>)>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                logs: Vec::new(),
                notes: Vec::new(),
                now: 1000,
                srv: ServerChat::default(),
                srv_chat_at: 0,
                ask_calls: Vec::new(),
                roster: BTreeMap::new(),
                roster_on: true,
                remotes: BTreeMap::new(),
                my_id: 7,
                my_name: "me".to_string(),
                server: "srv:30120".to_string(),
                me_valid: true,
                me: 50,
                coords: BTreeMap::new(),
                heading: 0.0,
                render_t: BTreeMap::new(),
                poses: BTreeMap::new(),
                hours: 14,
                minutes: 5,
                set_clock: Vec::new(),
                clipboard_ok: true,
                clipboard: Vec::new(),
                dead: false,
                health: Vec::new(),
                cleared: 0,
                rtt: 40,
                clock_have: true,
                fps: 60,
                fps_shown: false,
                fps_shown_sets: Vec::new(),
                script_cmd: false,
                script_calls: Vec::new(),
                blobs: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn chat_note(&mut self, tag: &str, text: &str, colour: u32) {
            self.notes.push((tag.to_string(), text.to_string(), colour));
        }
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn server_chat(&mut self) -> ServerChat {
            self.srv.clone()
        }
        fn set_srv_chat_at(&mut self, now: u64) {
            self.srv_chat_at = now;
        }
        fn ask_server_version(&mut self, listing: bool) {
            self.ask_calls.push(listing);
        }
        fn roster(&mut self) -> BTreeMap<u16, String> {
            self.roster.clone()
        }
        fn roster_on(&mut self) -> bool {
            self.roster_on
        }
        fn remote(&mut self, id: u16) -> Option<ChatRemote> {
            self.remotes.get(&id).cloned()
        }
        fn remotes(&mut self) -> Vec<(u16, ChatRemote)> {
            self.remotes
                .iter()
                .map(|(id, rm)| (*id, rm.clone()))
                .collect()
        }
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn my_name(&mut self) -> String {
            self.my_name.clone()
        }
        fn server_name(&mut self) -> String {
            self.server.clone()
        }
        fn me_valid(&mut self, _me: u64) -> bool {
            self.me_valid
        }
        fn player_ped(&mut self) -> u64 {
            self.me
        }
        fn entity_exists(&mut self, e: u64) -> bool {
            self.coords.contains_key(&e)
        }
        fn entity_coords(&mut self, e: u64) -> [f32; 3] {
            self.coords.get(&e).copied().unwrap_or([0.0; 3])
        }
        fn entity_heading(&mut self, _e: u64) -> f32 {
            self.heading
        }
        fn render_time(&mut self, id: u16, now: u64) -> u32 {
            self.render_t
                .get(&(id, now))
                .copied()
                .unwrap_or(now as u32)
        }
        fn pose_at(&mut self, id: u16, _t: u32) -> Option<[f32; 3]> {
            self.poses.get(&id).copied().flatten()
        }
        fn clock_hours(&mut self) -> i32 {
            self.hours
        }
        fn clock_minutes(&mut self) -> i32 {
            self.minutes
        }
        fn set_clock_time(&mut self, h: i32, m: i32, s: i32, pause: bool) {
            self.set_clock.push((h, m, s, pause));
        }
        fn set_clipboard(&mut self, text: &str) -> bool {
            self.clipboard.push(text.to_string());
            self.clipboard_ok
        }
        fn is_entity_dead(&mut self, _e: u64) -> bool {
            self.dead
        }
        fn set_entity_health(&mut self, e: u64, health: i32, source: u64, a: bool, b: bool) {
            self.health.push((e, health, source, a, b));
        }
        fn clear_chat(&mut self) {
            self.cleared += 1;
        }
        fn rtt_ms(&mut self) -> i32 {
            self.rtt
        }
        fn clock_have(&mut self) -> bool {
            self.clock_have
        }
        fn fps(&mut self) -> i32 {
            self.fps
        }
        fn fps_shown(&mut self) -> bool {
            self.fps_shown
        }
        fn set_fps_shown(&mut self, shown: bool) {
            self.fps_shown_sets.push(shown);
            self.fps_shown = shown;
        }
        fn scripts_command(&mut self, line: &str) -> bool {
            self.script_calls.push(line.to_string());
            self.script_cmd
        }
        fn send_blob(&mut self, kind: u8, body: Vec<u8>) {
            self.blobs.push((kind, body));
        }
    }

    #[test]
    fn helpers_format_names_colours_and_metres() {
        assert_eq!(join_names(&[]), "");
        assert_eq!(join_names(&["a".to_string()]), "/a");
        assert_eq!(
            join_names(&["a".to_string(), "b".to_string()]),
            "/a  /b"
        );
        assert_eq!(ping_colour(79), K_OK);
        assert_eq!(ping_colour(80), K_WARN);
        assert_eq!(ping_colour(159), K_WARN);
        assert_eq!(ping_colour(160), K_DANGER);
        assert_eq!(metres(999.4), "999 m");
        assert_eq!(metres(999.5), "1000 m");
        assert_eq!(metres(1000.0), "1.0 km");
        assert_eq!(metres(1543.2), "1.5 km");
    }

    #[test]
    fn help_lists_command_and_full_catalog_and_refreshes() {
        let mut h = Mock::new();
        h.srv = ServerChat {
            listed: true,
            fallback: false,
            commands: vec!["passive".to_string(), "help".to_string()],
        };
        let srv = h.srv.clone();
        help(&mut h, "/help help", &srv);
        assert_eq!(
            h.notes,
            vec![(
                "help".to_string(),
                "/help [command] \u{00B7} the commands and how to use them (the server's)"
                    .to_string(),
                K_AQUA
            )]
        );
        assert_eq!(h.logs, vec!["chat: [help] /help [command] \u{00B7} the commands and how to use them (the server's)"]);

        h.notes.clear();
        let srv = h.srv.clone();
        help(&mut h, "/help /passive", &srv);
        assert_eq!(
            h.notes,
            vec![(
                "help".to_string(),
                "/passive [status] \u{00B7} passive mode: nobody can hurt you, you hurt nobody (the server's)"
                    .to_string(),
                K_AQUA
            )]
        );
        h.notes.clear();
        h.srv.commands.push("teleport".to_string());
        let srv = h.srv.clone();
        help(&mut h, "/help /teleport", &srv);
        assert_eq!(
            h.notes,
            vec![(
                "help".to_string(),
                "/teleport \u{00B7} a command of the server (the server's)".to_string(),
                K_AQUA
            )]
        );
        h.srv.commands.pop();
        h.notes.clear();
        let srv = h.srv.clone();
        help(&mut h, "/help nope", &srv);
        assert_eq!(
            h.notes,
            vec![(
                "help".to_string(),
                "no command /nope here: /help lists them".to_string(),
                K_WARN
            )]
        );
        h.notes.clear();
        let none = ServerChat {
            listed: false,
            fallback: false,
            commands: Vec::new(),
        };
        help(&mut h, "/help", &none);
        assert_eq!(h.notes.len(), 4);
        assert_eq!(h.notes[0].0, "help");
        assert!(h.notes[0].1.starts_with("Yours: /help  /clear"));
        assert!(h.notes[0].1.contains("/help"));
        assert_eq!(
            h.notes[1],
            (
                "help".to_string(),
                "This server does not list its commands (an older one): /passive /pvp /team if it has them.".to_string(),
                K_SUNSET
            )
        );
        assert_eq!(
            h.notes[2],
            (
                "help".to_string(),
                "F8: the console (debug, resmon, the test commands: /ents  /mark  /clearworld  /tasks  /scripts  /controls)".to_string(),
                K_MIST
            )
        );
        assert_eq!(h.notes[3].1, "/help <command>: how to use it. Tab completes, Up/Down: lines sent, Shift selects, Ctrl+C/X/V/A, PgUp/PgDn scroll, Ctrl+Up/Down pick a line to copy.");
        assert_eq!(h.srv_chat_at, 1000);
        assert_eq!(h.ask_calls, vec![false]);

        h.notes.clear();
        h.srv = ServerChat {
            listed: true,
            fallback: false,
            commands: Vec::new(),
        };
        let srv = h.srv.clone();
        help(&mut h, "/help", &srv);
        assert_eq!(h.notes[0].1.starts_with("Yours: /help"), true);
        assert_eq!(h.notes[1].1, "This server has no commands of its own.");
        h.notes.clear();
        h.srv.commands = vec!["passive".to_string()];
        let srv = h.srv.clone();
        help(&mut h, "/help", &srv);
        assert_eq!(h.notes[1].1, "Server: /passive");
    }

    #[test]
    fn players_merge_roster_remotes_and_me() {
        let mut h = Mock::new();
        h.roster.insert(1, "ann".to_string());
        h.roster.insert(2, "bob".to_string());
        let mut ped = ChatRemote {
            kind: K_ENTITY_PLAYER,
            name: "bob".to_string(),
            spawned: true,
            ped: 200,
        };
        h.remotes.insert(2, ped.clone());
        ped.kind = 2;
        h.remotes.insert(3, ped.clone());
        ped.kind = K_ENTITY_PLAYER;
        ped.name = String::new();
        h.remotes.insert(4, ped.clone());
        ped.name = "mirror".to_string();
        h.remotes.insert(K_MIRROR_ID, ped);
        let all = players(&mut h);
        assert_eq!(
            all,
            BTreeMap::from([
                (1, "ann".to_string()),
                (2, "bob".to_string()),
                (7, "me".to_string()),
            ])
        );
        h.my_id = -1;
        let all = players(&mut h);
        assert!(!all.contains_key(&7));
    }

    #[test]
    fn player_pos_prefers_spawned_entity_then_pose() {
        let mut h = Mock::new();
        assert_eq!(player_pos(&mut h, 1, 100), None);
        let rm = ChatRemote {
            kind: K_ENTITY_PLAYER,
            name: "a".to_string(),
            spawned: true,
            ped: 100,
        };
        h.remotes.insert(1, rm.clone());
        assert_eq!(player_pos(&mut h, 1, 100), None);
        h.coords.insert(100, [1.0, 2.0, 3.0]);
        assert_eq!(player_pos(&mut h, 1, 100), Some([1.0, 2.0, 3.0]));
        h.remotes.insert(
            1,
            ChatRemote {
                spawned: false,
                ped: 100,
                ..rm
            },
        );
        assert_eq!(player_pos(&mut h, 1, 100), None);
        h.poses.insert(1, Some([4.0, 5.0, 6.0]));
        h.render_t.insert((1, 100), 77);
        assert_eq!(player_pos(&mut h, 1, 100), Some([4.0, 5.0, 6.0]));
    }

    #[test]
    fn players_list_reports_count_distances_you_far_and_chunks() {
        let mut h = Mock::new();
        h.me = 50;
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.roster.insert(7, "me".to_string());
        h.roster.insert(1, "ann".to_string());
        h.remotes.insert(
            1,
            ChatRemote {
                kind: K_ENTITY_PLAYER,
                name: "ann".to_string(),
                spawned: true,
                ped: 100,
            },
        );
        h.coords.insert(100, [30.0, 40.0, 0.0]);
        h.remotes.insert(
            2,
            ChatRemote {
                kind: K_ENTITY_PLAYER,
                name: "far".to_string(),
                spawned: false,
                ped: 200,
            },
        );
        h.remotes.insert(
            3,
            ChatRemote {
                kind: K_ENTITY_PLAYER,
                name: "pose".to_string(),
                spawned: false,
                ped: 300,
            },
        );
        h.poses.insert(3, Some([1200.0, 0.0, 0.0]));
        h.roster_on = false;
        players_list(&mut h, 50, 1000);
        assert_eq!(h.notes[0].0, "players");
        assert_eq!(
            h.notes[0].1,
            "4 players in the server (in range: this server does not send its list)"
        );
        assert_eq!(h.notes[0].2, K_AQUA);
        assert_eq!(
            h.notes[1].1,
            "#1 ann 50 m \u{00B7} #2 far (far) \u{00B7} #3 pose 1.2 km \u{00B7} #7 me (you)"
        );
        assert_eq!(h.notes[1].2, K_MIST);

        let mut h = Mock::new();
        h.roster.insert(1, "one".to_string());
        h.roster_on = true;
        h.me_valid = false;
        players_list(&mut h, 50, 1000);
        assert_eq!(h.notes[0].1, "2 players in the server");
        assert_eq!(h.notes[1].1, "#1 one (far) \u{00B7} #7 me (you)");

        let mut h = Mock::new();
        for id in 1..=7u16 {
            h.roster.insert(id, format!("n{}", id));
        }
        h.my_id = 99;
        players_list(&mut h, 50, 1000);
        assert_eq!(h.notes.len(), 3);
        assert_eq!(
            h.notes[1].1,
            "#1 n1 (far) \u{00B7} #2 n2 (far) \u{00B7} #3 n3 (far) \u{00B7} #4 n4 (far) \u{00B7} #5 n5 (far) \u{00B7} #6 n6 (far)"
        );
        assert_eq!(h.notes[2].1, "#7 n7 (far) \u{00B7} #99 me (you)");
    }

    #[test]
    fn time_cmd_and_step_report_and_warn_on_kept_clock() {
        let mut h = Mock::new();
        let mut c = ChatCmds::new();
        time_cmd(&mut h, &mut c, "/time", 1000);
        assert_eq!(
            h.notes[0],
            (
                "time".to_string(),
                "14:05 in your game (/time 14:30, day or night sets it, only for you)"
                    .to_string(),
                K_AQUA
            )
        );
        h.notes.clear();
        time_cmd(&mut h, &mut c, "/time nope", 1000);
        assert_eq!(
            h.notes[0],
            (
                "time".to_string(),
                "/time <hh[:mm]> or day, night, dawn, dusk".to_string(),
                K_WARN
            )
        );
        h.notes.clear();
        time_cmd(&mut h, &mut c, "/time 22:30", 1000);
        assert_eq!(h.set_clock, vec![(22, 30, 0, false)]);
        assert_eq!(c.time, TimeAsk { on: true, h: 22, m: 30, at: 1500 });
        assert_eq!(h.notes[0].1, "14:05 -> 22:30, only in your game");
        time_step(&mut h, &mut c, 1499);
        assert!(c.time.on);
        h.hours = 22;
        h.minutes = 45;
        h.notes.clear();
        time_step(&mut h, &mut c, 1500);
        assert!(!c.time.on);
        assert_eq!(h.logs.last().unwrap(), "time: asked 22:30, the clock says 22:45");
        assert!(h.notes.is_empty());

        h.notes.clear();
        h.logs.clear();
        time_cmd(&mut h, &mut c, "/time 10", 2000);
        h.hours = 9;
        h.minutes = 5;
        time_step(&mut h, &mut c, 2500);
        assert_eq!(
            h.notes.last().unwrap(),
            &(
                "time".to_string(),
                "the game kept its own clock (9:05)".to_string(),
                K_WARN
            )
        );
        assert_eq!(h.logs[1], "time: asked 10:00, the clock says 09:05");
    }

    #[test]
    fn run_covers_each_local_command() {
        let mut h = Mock::new();
        let mut c = ChatCmds::new();
        let srv = ServerChat::default();
        assert!(!run(&mut h, &mut c, "nope", "/nope", &srv, 1000));
        run(&mut h, &mut c, "clear", "/clear", &srv, 1000);
        assert_eq!(h.cleared, 1);
        h.notes.clear();
        run(&mut h, &mut c, "id", "/id", &srv, 1000);
        assert_eq!(
            h.notes[0],
            (
                "id".to_string(),
                "you are #7 me on srv:30120".to_string(),
                K_AQUA
            )
        );
        h.notes.clear();
        h.coords.insert(50, [1.25, -2.5, 3.0]);
        h.heading = -1.0;
        run(&mut h, &mut c, "pos", "/pos", &srv, 1000);
        assert_eq!(h.clipboard, vec!["1.2 -2.5 3.0"]);
        assert_eq!(
            h.notes[0].1,
            "1.2 -2.5 3.0 \u{00B7} heading 303 (copied)"
        );
        h.notes.clear();
        h.clipboard_ok = false;
        h.me_valid = false;
        run(&mut h, &mut c, "pos", "/pos", &srv, 1000);
        assert_eq!(h.notes[0], ("pos".to_string(), "no character of yours yet".to_string(), K_WARN));
        run(&mut h, &mut c, "kill", "/kill", &srv, 1000);
        assert_eq!(h.notes[1], ("kill".to_string(), "nothing to do".to_string(), K_WARN));
        h.me_valid = true;
        h.dead = true;
        run(&mut h, &mut c, "kill", "/kill", &srv, 1000);
        assert_eq!(h.notes[2].1, "nothing to do");
        h.dead = false;
        h.notes.clear();
        run(&mut h, &mut c, "kill", "/kill", &srv, 1000);
        assert_eq!(h.health, vec![(50, 0, 0, true, true)]);
        assert_eq!(h.notes[0], ("kill".to_string(), "down".to_string(), K_DANGER));
        h.notes.clear();
        run(&mut h, &mut c, "ping", "/ping", &srv, 1000);
        assert_eq!(h.notes[0], ("ping".to_string(), "40 ms to srv:30120".to_string(), K_OK));
        h.rtt = 200;
        h.clock_have = false;
        run(&mut h, &mut c, "ping", "/ping", &srv, 1000);
        assert_eq!(
            h.notes[1],
            (
                "ping".to_string(),
                "200 ms to srv:30120 (not measured yet)".to_string(),
                K_DANGER
            )
        );
        h.notes.clear();
        run(&mut h, &mut c, "fps", "/fps", &srv, 1000);
        assert_eq!(h.fps_shown_sets, vec![true]);
        assert_eq!(
            h.notes[0],
            (
                "fps".to_string(),
                "60 frames a second (16.7 ms each) \u{00B7} counter on, top centre (/fps again: off)".to_string(),
                K_AQUA
            )
        );
        h.fps = 0;
        run(&mut h, &mut c, "fps", "/fps", &srv, 1000);
        assert_eq!(h.fps_shown_sets, vec![true, false]);
        assert_eq!(
            h.notes[1].1,
            "0 frames a second (0.0 ms each) \u{00B7} counter off"
        );
        h.notes.clear();
        h.notes.clear();
        run(&mut h, &mut c, "time", "/time 08:15", &srv, 5000);
        assert_eq!(h.notes[0].1, "14:05 -> 08:15, only in your game");
    }

    #[test]
    fn line_routes_me_debug_help_scripts_server_fallback_unknown() {
        let mut h = Mock::new();
        let mut c = ChatCmds::new();
        assert!(!line(&mut h, &mut c, "hello", 100));
        assert!(!line(&mut h, &mut c, "/", 100));
        assert!(line(&mut h, &mut c, "/me", 100));
        assert_eq!(
            h.notes[0],
            (
                "me".to_string(),
                "/me <what you do>: * me waves".to_string(),
                K_WARN
            )
        );
        h.notes.clear();
        assert!(line(&mut h, &mut c, "/ents", 100));
        assert_eq!(
            h.notes[0].1,
            "/ents is in the F8 console now (with debug on: debug 1 there)"
        );
        h.notes.clear();
        assert!(!line(&mut h, &mut c, "/me waves", 100));
        assert!(h.notes.is_empty());

        h.srv = ServerChat {
            listed: true,
            fallback: false,
            commands: vec!["help".to_string()],
        };
        assert!(!line(&mut h, &mut c, "/help", 100));
        assert_eq!(h.notes.len(), 4);
        h.notes.clear();
        assert!(line(&mut h, &mut c, "/passive", 100));
        assert_eq!(h.notes[0].1, "no command /passive here or on this server: /help lists them");
        h.notes.clear();
        h.blobs.clear();
        h.srv = ServerChat {
            listed: true,
            fallback: true,
            commands: Vec::new(),
        };
        assert!(line(&mut h, &mut c, "/passive on", 100));
        assert_eq!(h.blobs.len(), 1);
        assert_eq!(h.blobs[0].0, K_KIND_EVENT);
        assert_eq!(h.blobs[0].1, chatcmd::fallback_request("/passive on"));
        h.blobs.clear();
        h.script_calls.clear();
        h.script_cmd = true;
        assert!(line(&mut h, &mut c, "/passive on", 100));
        assert_eq!(h.script_calls, vec!["/passive on"]);
        assert!(h.blobs.is_empty());
        h.script_cmd = false;
        h.script_calls.clear();
        assert!(line(&mut h, &mut c, "/clear", 100));
        assert!(h.script_calls.is_empty());
        assert_eq!(h.cleared, 1);

        h.srv = ServerChat {
            listed: false,
            fallback: false,
            commands: Vec::new(),
        };
        h.script_cmd = true;
        assert!(line(&mut h, &mut c, "/passive", 100));
        assert_eq!(h.script_calls, vec!["/passive"]);
        h.script_cmd = false;
        assert!(!line(&mut h, &mut c, "/passive", 100));
    }

    #[test]
    fn queue_caps_at_32_runs_lines_and_sends_chat_or_command_blob() {
        let mut h = Mock::new();
        let mut c = ChatCmds::new();
        for i in 0..40 {
            send_chat(&mut c, format!("line{}", i));
        }
        assert_eq!(c.queue.len(), 32);
        h.now = 1000;
        chat_queue_step(&mut h, &mut c);
        assert!(c.queue.is_empty());
        assert_eq!(h.blobs.len(), 32);
        assert_eq!(h.blobs[0], (K_KIND_CHAT, b"line0".to_vec()));
        assert_eq!(h.logs[0], "chat: sent 5 bytes");
        h.blobs.clear();
        h.logs.clear();
        let mut q = VecDeque::new();
        q.push_back("/clear".to_string());
        c.queue = q;
        h.now = 2000;
        chat_queue_step(&mut h, &mut c);
        assert_eq!(h.cleared, 1);
        assert!(h.blobs.is_empty());
        assert!(h.logs.is_empty());
        h.cleared = 0;
        step(&mut h, &mut c, 50, 2000);
        let mut c2 = ChatCmds::new();
        c2.time = TimeAsk { on: true, h: 12, m: 0, at: 100 };
        h.hours = 12;
        h.minutes = 0;
        step(&mut h, &mut c2, 50, 100);
        assert!(!c2.time.on);
        assert_eq!(h.logs.last().unwrap(), "time: asked 12:00, the clock says 12:00");
    }
}
