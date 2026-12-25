use crate::concore;
use crate::personal;
use std::collections::VecDeque;
use vimp_ui::palette::{AQUA, DANGER, FLAMINGO, MIST, MIST2, OK, SAND, SUN, SUNSET, WARN};
use vimp_ui::{
    BadgeView, ChatHint, ChatLine, ChatView, JoinScreenView, LostView, MenuRow, MenuView, Notice,
    RowView, TagView, VoiceView,
};

pub const USAGE: &str = "ui_preview <background> <out.png> [width height] [scene]";
pub const DEFAULT_WIDTH: i32 = 1920;
pub const DEFAULT_HEIGHT: i32 = 1080;
pub const DEFAULT_SCENE: i32 = 0;
pub const PASSES: i32 = 12;
pub const FRAME_FLAGS: i32 = 100000;
pub const CLEAR_ARGB: u32 = 0xFF3C5A78;
pub const K_NOTICE_MS: u64 = 5000;
pub const K_NOTICE_CAP: usize = 5;
pub const K_CHAT_KEPT: usize = 200;
pub const SAVED: &str = "saved";
pub const COULD_NOT_SAVE: &str = "could not save";

pub fn wtoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && (b[i] as char).is_ascii_whitespace() {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        neg = b[i] == b'-';
        i += 1;
    }
    let mut acc: i64 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        acc = acc * 10 + (b[i] - b'0') as i64;
        if acc > i32::MAX as i64 + 1 {
            acc = i32::MAX as i64 + 1;
        }
        i += 1;
    }
    let v = if neg { -acc } else { acc };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

pub fn colour_argb(c: u32) -> u32 {
    let a = c & 0xFF;
    let r = (c >> 24) & 0xFF;
    let g = (c >> 16) & 0xFF;
    let b = (c >> 8) & 0xFF;
    (a << 24) | (r << 16) | (g << 8) | b
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleDraw {
    pub width: i32,
    pub height: i32,
    pub now: u64,
    pub entry: String,
    pub finding: bool,
    pub fit: Vec<String>,
    pub last_edit: u64,
    pub picked: u64,
    pub picked_text: String,
    pub filter_text: String,
    pub filter_level: concore::Level,
    pub wanted: Vec<String>,
    pub found: usize,
}

pub fn console_rows(_width: i32, height: i32) -> usize {
    let unit = height as f32 / 1080.0;
    let u = |v: f32| -> f32 { (v * unit).round() };
    let y = u(16.0);
    let h = ((height as f32) * 0.44).round();
    let row_h = u(21.0);
    let bar_h = u(36.0);
    let top = y + u(34.0) + u(10.0);
    let bar_y = y + h - bar_h - u(8.0);
    let n = ((bar_y - top - u(6.0)) / row_h) as i32;
    n.max(1) as usize
}

pub trait Host {
    fn env(&mut self, name: &str) -> Option<String>;
    fn read_file(&mut self, path: &str) -> Option<Vec<u8>>;
    fn stderr(&mut self, line: &str);
    fn set_colour(&mut self, name: &str, rgb: u32);
    fn kit_init(&mut self) -> bool;
    fn create_canvas(&mut self, w: i32, h: i32);
    fn set_interpolation(&mut self, high_quality_bicubic: bool);
    fn set_pixel_offset_half(&mut self);
    fn draw_background(&mut self, path: &str, w: i32, h: i32) -> bool;
    fn clear(&mut self, argb: u32);
    fn begin_frame(&mut self, w: i32, h: i32, scale: f32, flags: i32);
    fn tag(&mut self, v: &TagView);
    fn player_list(&mut self, rows: &[RowView], more: usize, title: &str, summary: &str, key: &str);
    fn notices(&mut self, list: &[Notice]);
    fn chat_box(&mut self, lines: &[ChatLine], v: &ChatView);
    fn badge(&mut self, v: &BadgeView);
    fn menu(&mut self, v: &MenuView);
    fn voice_hud(&mut self, v: &VoiceView);
    fn voice_corner(&mut self, v: &VoiceView);
    fn fps_badge(&mut self, fps: i32);
    fn join_screen(&mut self, v: &JoinScreenView);
    fn lost_box(&mut self, v: &LostView);
    fn console(&mut self, v: &ConsoleDraw);
    fn save_png(&mut self, path: &str) -> bool;
    fn stdout(&mut self, line: &str);
    fn textures(&self) -> i32;
}

pub struct Preview {
    pub width: i32,
    pub height: i32,
    pub scene: i32,
    pub now: u64,
    pub notices: VecDeque<Notice>,
    pub chat: VecDeque<ChatLine>,
    pub log: concore::Log,
    pub view: concore::View,
}

impl Default for Preview {
    fn default() -> Self {
        Self::new()
    }
}

impl Preview {
    pub fn new() -> Self {
        Preview {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            scene: DEFAULT_SCENE,
            now: 0,
            notices: VecDeque::new(),
            chat: VecDeque::new(),
            log: concore::Log::new(2000),
            view: concore::View::new(),
        }
    }

    pub fn notify(&mut self, strong: &str, rest: &str, colour: u32) {
        if self.notices.len() >= K_NOTICE_CAP {
            self.notices.pop_front();
        }
        self.notices.push_back(Notice {
            strong: strong.to_string(),
            rest: rest.to_string(),
            colour,
            born: self.now,
        });
    }

    pub fn chat_line(&mut self, name: &str, body: &str, colour: u32) {
        self.chat
            .push_back(ChatLine::player(name, body, colour, self.now));
        while self.chat.len() > K_CHAT_KEPT {
            self.chat.pop_front();
        }
    }

    pub fn chat_note(&mut self, tag: &str, body: &str, colour: u32) {
        self.chat.push_back(ChatLine::note(tag, body, colour, self.now));
        while self.chat.len() > K_CHAT_KEPT {
            self.chat.pop_front();
        }
    }

    pub fn prune_notices(&mut self) {
        while let Some(front) = self.notices.front() {
            if self.now.saturating_sub(front.born) > K_NOTICE_MS {
                self.notices.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn said(&self, res: &str, text: &str) {
        self.log
            .push(&format!("[{}] {}", res, text), concore::said_level(text), false);
    }
}

fn tag_v(
    name: &str,
    state: &str,
    accent: u32,
    down: bool,
    health: f32,
    dist: f32,
    sx: f32,
    sy: f32,
    k: f32,
    fade: f32,
) -> TagView {
    TagView {
        name: name.to_string(),
        state: state.to_string(),
        accent,
        down,
        health,
        dist,
        sx,
        sy,
        k,
        fade,
        ..Default::default()
    }
}

fn row_v(
    name: &str,
    state: &str,
    colour: u32,
    down: bool,
    me: bool,
    health: f32,
    dist: f32,
) -> RowView {
    RowView {
        name: name.to_string(),
        state: state.to_string(),
        colour,
        down,
        me,
        health,
        dist,
        ..Default::default()
    }
}

fn row_far(name: &str) -> RowView {
    RowView {
        name: name.to_string(),
        state: "far".to_string(),
        colour: MIST2,
        away: true,
        ..Default::default()
    }
}

fn badge_v(link: i32, server: &str, name: &str, reason: &str, ping: i32) -> BadgeView {
    BadgeView {
        link,
        server: server.to_string(),
        name: name.to_string(),
        reason: reason.to_string(),
        ping,
        ..Default::default()
    }
}

fn mrow(group: &str, label: &str, value: &str, hint: &str, toggle: i32) -> MenuRow {
    MenuRow {
        group: group.to_string(),
        label: label.to_string(),
        value: value.to_string(),
        hint: hint.to_string(),
        toggle,
        ..Default::default()
    }
}

fn with_level(mut r: MenuRow, level: f32) -> MenuRow {
    r.level = level;
    r
}

fn with_meter(mut r: MenuRow, meter: f32, mark: f32) -> MenuRow {
    r.meter = meter;
    r.mark = mark;
    r
}

fn with_button(mut r: MenuRow) -> MenuRow {
    r.button = true;
    r
}

pub fn run<H: Host + ?Sized>(host: &mut H, args: &[String]) -> i32 {
    if args.len() < 3 {
        host.stderr(&format!("{}\n", USAGE));
        return 2;
    }
    let mut p = Preview::new();
    if args.len() >= 5 {
        p.width = wtoi(&args[3]);
        p.height = wtoi(&args[4]);
    }
    p.scene = if args.len() >= 6 { wtoi(&args[5]) } else { 0 };
    if let Some(theme) = host.env("VIMP_PREVIEW_THEME") {
        if !theme.is_empty() {
            let data = host.read_file(&theme);
            let text = match &data {
                Some(bytes) => String::from_utf8_lossy(bytes).into_owned(),
                None => String::new(),
            };
            let mut problems = Vec::new();
            for (name, rgb) in personal::theme_colours(&text, &mut problems) {
                host.set_colour(&name, rgb);
            }
            for problem in &problems {
                host.stderr(&format!("theme: {}\n", problem));
            }
            if data.is_none() {
                host.stderr(&format!("theme: cannot read {}\n", theme));
                return 1;
            }
        }
    }
    if !host.kit_init() {
        return 1;
    }
    host.create_canvas(p.width, p.height);
    host.set_interpolation(true);
    if !host.draw_background(&args[1], p.width, p.height) {
        host.clear(CLEAR_ARGB);
    }
    host.set_interpolation(false);
    host.set_pixel_offset_half();
    let sx = p.width as f32 / 1920.0;
    let sy = p.height as f32 / 1080.0;
    for pass in 0..PASSES {
        if pass > 0 {
            host.set_interpolation(true);
            if !host.draw_background(&args[1], p.width, p.height) {
                host.clear(CLEAR_ARGB);
            }
            host.set_interpolation(false);
        }
        host.begin_frame(p.width, p.height, 1.0, FRAME_FLAGS);
        p.frame(host, pass, sx, sy);
    }
    let ok = host.save_png(&args[2]);
    host.stdout(&format!(
        "{}: {} textures\n",
        if ok { SAVED } else { COULD_NOT_SAVE },
        host.textures()
    ));
    if ok {
        0
    } else {
        1
    }
}

impl Preview {
    fn frame<H: Host + ?Sized>(&mut self, host: &mut H, pass: i32, sx: f32, sy: f32) {
        let scene = self.scene;
        if scene == 0 {
            self.scene_zero(host, pass, sx, sy);
        } else if scene == 4 {
            self.scene_menu(host);
        } else if scene == 5 || scene == 7 {
            self.scene_voice(host, scene, sx, sy);
        } else if scene == 11 || scene == 12 {
            self.scene_corner(host, scene);
        } else if scene == 6 {
            self.scene_voice_rows(host);
        } else if scene == 10 {
            self.scene_debug(host);
        } else if scene == 12 || scene == 13 || scene == 14 {
            self.scene_chat(host, scene, pass);
        } else if scene == 22 || scene == 23 {
            self.scene_join(host, scene);
        } else if scene == 21 {
            host.join_screen(&JoinScreenView {
                phase: 2,
                server: "Leonida Roleplay · 190.12.44.7:7788".to_string(),
                player: "Alex".to_string(),
                headline: "DOWNLOADING RESOURCES".to_string(),
                detail: "sessionmanager/shared.lua".to_string(),
                progress: 0.54,
                resource_count: 3,
                log: vec![
                    "Connecting to 190.12.44.7:7788".to_string(),
                    "Sending handshake...".to_string(),
                    "Requesting resources...".to_string(),
                    "Downloading sessionmanager/fxmanifest.lua".to_string(),
                    "Downloading sessionmanager/shared.lua".to_string(),
                    "Downloading hardcap/server.lua".to_string(),
                ],
            });
        } else if scene == 15 || scene == 16 {
            host.badge(&badge_v(2, "190.12.44.7:7788", "Alex", "", 0));
            host.lost_box(&LostView {
                server: "201.188.198.177:7789".to_string(),
                left: 2,
                frac: 0.12,
                dropped: scene == 16,
            });
        } else if (17..=20).contains(&scene) {
            self.scene_console(host, scene, pass);
        } else if scene == 8 {
            host.badge(&badge_v(
                0,
                "Leonida Roleplay",
                "Alex",
                "queue: You are number 3 of 12 in the queue.\nallowlist: Checking your account...",
                0,
            ));
        } else if scene == 9 {
            host.badge(&badge_v(
                3,
                "Leonida Roleplay",
                "Alex",
                "You are not on the allow list of this server. Ask for a place on our community page, with the name you play with and the license identifier shown in the log, and come back once someone answers you.",
                0,
            ));
        } else {
            host.player_list(&[], 0, "PLAYERS", "0 near", "F3");
            let link = if scene == 1 {
                0
            } else if scene == 2 {
                2
            } else {
                3
            };
            host.badge(&badge_v(link, "190.12.44.7:7788", "Alex", "server full", 0));
        }
    }

    fn scene_zero<H: Host + ?Sized>(&mut self, host: &mut H, pass: i32, sx: f32, sy: f32) {
        let c = tag_v("Sofia", "down", DANGER, true, 0.0, 62.0, 1240.0 * sx, 545.0 * sy, 0.78, 0.85);
        let mut a = tag_v("Lucia", "", SAND, false, 0.82, 4.0, 606.0 * sx, 262.0 * sy, 1.0, 1.0);
        let b = tag_v("Mateo", "armed", SUNSET, false, 0.46, 5.0, 700.0 * sx, 156.0 * sy, 1.0, 1.0);
        a.typing = true;
        host.tag(&c);
        host.tag(&a);
        host.tag(&b);
        let rows = vec![
            row_v("Alex", "you", SUN, false, true, 1.0, -1.0),
            row_v("Lucia", "", OK, false, false, 0.82, 4.0),
            row_v("Mateo", "armed", SUNSET, false, false, 0.46, 5.0),
            row_v("Tomas R.", "driving", OK, false, false, 1.0, 38.0),
            row_v("Sofia", "down", DANGER, true, false, 0.0, 62.0),
            row_v("TheLongestPlayerNameInLeonida", "passenger", OK, false, false, 0.64, 1200.0),
            row_far("Nico"),
            row_far("Vale"),
        ];
        host.player_list(&rows, 42, "PLAYERS", "50 online · 5 near", "F3");
        if pass == 0 {
            self.notices.clear();
            self.chat.clear();
            self.notify("", "Unstable connection · 212 ms", WARN);
            self.notify("Picked up", "Pistol", SUN);
            let born = self.now.wrapping_sub(1000);
            for n in self.notices.iter_mut() {
                n.born = born;
            }
            self.chat_line("", "Tomas R. joined the server", MIST);
            self.chat_line("Lucia", "heading to the port, race at 10", AQUA);
            self.chat_line("Mateo", "coming, can someone pick me up", SUNSET);
            self.chat_line("Tomas R.", "on my way, I am in Ocean Beach", FLAMINGO);
        }
        self.prune_notices();
        let notices: Vec<Notice> = self.notices.iter().cloned().collect();
        host.notices(&notices);
        let mut cv = ChatView {
            typing: true,
            entry: "give me 2 min".to_string(),
            ..Default::default()
        };
        cv.cur = cv.entry.len();
        cv.sel_lo = cv.cur;
        cv.sel_hi = cv.entry.len();
        let lines: Vec<ChatLine> = self.chat.iter().cloned().collect();
        host.chat_box(&lines, &cv);
        host.badge(&badge_v(1, "Leonida Roleplay", "Alex", "", 38));
    }

    fn scene_menu<H: Host + ?Sized>(&mut self, host: &mut H) {
        host.player_list(
            &[row_v("Alex", "you", SUN, false, true, 1.0, -1.0)],
            0,
            "PLAYERS",
            "0 near",
            "F3",
        );
        host.badge(&badge_v(1, "Leonida Roleplay", "Alex", "", 38));
        let rows = vec![
            mrow("Interface", "Debug panel", "", "The network and sync panel, top left, and the world marks.", 0),
            mrow("Interface", "Name tags", "", "Names, health and state over other players.", 1),
            with_level(mrow("Interface", "Name tag distance", "150 m", "", -1), 0.5),
            mrow("Interface", "Player list", "", "", 1),
            mrow("Interface", "Notices", "", "", 1),
            mrow("Interface", "Text chat", "", "", 1),
            with_level(mrow("Interface", "Interface size", "100%", "", -1), 0.4),
            mrow("Voice", "Voice chat", "", "", 1),
            mrow("Voice", "Talk", "Push to talk", "", -1),
            with_level(mrow("Voice", "Voice volume", "100%", "", -1), 4.0 / 7.0),
            with_level(mrow("Voice", "Microphone gain", "100%", "", -1), 0.4),
        ];
        host.menu(&MenuView {
            key_name: "F2".to_string(),
            sel: 1,
            status: "Saved".to_string(),
            rows,
            ..Default::default()
        });
    }

    fn scene_voice<H: Host + ?Sized>(&mut self, host: &mut H, scene: i32, sx: f32, sy: f32) {
        let mut a = tag_v("Lucia", "", SAND, false, 0.82, 4.0, 606.0 * sx, 262.0 * sy, 1.0, 1.0);
        a.talking = scene == 5;
        let mut b = tag_v("Mateo", "armed", SUNSET, false, 0.46, 9.0, 1100.0 * sx, 300.0 * sy, 0.9, 1.0);
        b.talking = scene == 5;
        host.tag(&a);
        host.tag(&b);
        let mut rows = vec![
            row_v("Alex", "you", SUN, false, true, 1.0, -1.0),
            row_v("Lucia", "", OK, false, false, 0.82, 4.0),
            row_v("Mateo", "armed", SUNSET, false, false, 0.46, 9.0),
        ];
        rows[0].talking = true;
        rows[1].talking = scene == 5;
        rows[2].talking = scene == 5;
        host.player_list(&rows, 0, "PLAYERS", "2 near", "F3");
        host.badge(&badge_v(1, "Leonida Roleplay", "Alex", "", 38));
        let mut v = VoiceView {
            talking: true,
            level: if scene == 5 { 0.12 } else { 0.0 },
            status_colour: OK,
            ..Default::default()
        };
        if scene == 5 {
            v.status = "HEARD BY 2 PLAYERS".to_string();
            v.talkers = vec!["Lucia".to_string(), "Mateo".to_string()];
        } else {
            v.status = "NO REPLY FROM THE SERVER".to_string();
            v.status_colour = DANGER;
            v.warn = "THE MICROPHONE HEARS NOTHING".to_string();
        }
        host.voice_hud(&v);
    }

    fn scene_corner<H: Host + ?Sized>(&mut self, host: &mut H, scene: i32) {
        host.badge(&badge_v(1, "Leonida Roleplay", "Alex", "", 38));
        let mut v = VoiceView {
            talking: scene == 11,
            level: 0.12,
            status_colour: OK,
            ..Default::default()
        };
        if scene == 11 {
            v.status = "HEARD BY 2 PLAYERS".to_string();
            v.talkers = vec!["Lucia".to_string(), "Mateo".to_string()];
        }
        host.voice_corner(&v);
    }

    fn scene_voice_rows<H: Host + ?Sized>(&mut self, host: &mut H) {
        host.badge(&badge_v(1, "Leonida Roleplay", "Alex", "", 38));
        let idle = VoiceView {
            idle: "PUSH N TO TALK".to_string(),
            warn: "YOU HEAR YOURSELF (SETTINGS)".to_string(),
            status_colour: OK,
            ..Default::default()
        };
        host.voice_hud(&idle);
        let rows = vec![
            mrow("Voice", "Voice chat", "", "", 1),
            mrow("Voice", "Talk", "Push to talk", "", -1),
            with_level(mrow("Voice", "Voice volume", "100%", "", -1), 4.0 / 7.0),
            with_level(mrow("Voice", "Microphone gain", "100%", "", -1), 0.4),
            mrow("Microphone and speakers", "Microphone", "Headset Microphone (Arctis 7 Chat)", "", -1),
            mrow(
                "Microphone and speakers",
                "Speakers or headphones",
                "Default: Speakers (Realtek(R) Audio)",
                "",
                -1,
            ),
            with_meter(
                mrow(
                    "Microphone and speakers",
                    "Microphone level",
                    "",
                    "Speak: the bar moves. The tick is where the open microphone starts.",
                    -1,
                ),
                0.62,
                0.45,
            ),
            mrow("Microphone and speakers", "Hear yourself", "", "", 1),
            with_button(mrow("Microphone and speakers", "Test the speakers", "Play", "", -1)),
        ];
        host.menu(&MenuView {
            key_name: "F2".to_string(),
            sel: 6,
            rows,
            ..Default::default()
        });
    }
}

impl Preview {
    fn scene_debug<H: Host + ?Sized>(&mut self, host: &mut H) {
        host.badge(&badge_v(1, "Leonida Roleplay", "Alex", "", 38));
        let p = "Players and world";
        let c = "Combat";
        let w = "Weapons";
        let v = "Vehicles";
        let o = "Outfits";
        let n = "Connection";
        let rows = vec![
            mrow(p, "Player blips", "", "", 1),
            mrow(p, "Players only", "", "", 1),
            mrow(p, "Empty world", "", "", 1),
            mrow(p, "Interpolation", "Hermite", "", -1),
            mrow(p, "Adaptive delay", "", "", 1),
            mrow(c, "Damage by me", "1: record or shot", "", -1),
            mrow(c, "Damage sync", "", "", 1),
            mrow(c, "Melee sync", "", "", 1),
            mrow(c, "Melee blame", "", "", 1),
            mrow(c, "Melee react", "", "", 1),
            mrow(c, "Hurt apply", "1: game damage", "", -1),
            mrow(c, "Copy hit guard", "", "", 1),
            mrow(c, "Shot sync", "", "", 1),
            mrow(c, "Drive-by shots", "", "", 1),
            mrow(c, "Aim sync", "", "", 1),
            mrow(c, "Shot task", "", "", 0),
            mrow(c, "Death sync", "", "", 1),
            mrow(w, "Weapon give", "", "", 1),
            mrow(w, "Weapon give, second way", "", "", 1),
            mrow(w, "Weapon drops", "", "", 1),
            mrow(w, "Drop on death", "", "", 1),
            mrow(w, "Drop key", "None", "", -1),
            mrow(w, "Pick up key", "E", "", -1),
            mrow(v, "Sirens", "", "", 0),
            mrow(v, "Vehicle damage", "", "", 1),
            mrow(v, "Burnouts", "", "", 1),
            mrow(o, "Outfit mode", "0: pool", "How copies are dressed; changing it dresses them again.", -1),
            mrow(o, "Outfit sync (restart)", "", "", 1),
            mrow(o, "Outfit body (restart)", "1", "", -1),
            mrow(o, "Outfit allowed bodies (restart)", "", "", 1),
            with_level(mrow(n, "Connection lost after", "3 s", "", -1), 2.0 / 6.0),
            with_level(mrow(n, "Countdown", "15 s", "", -1), 2.0 / 5.0),
            mrow(n, "Close the game", "", "", 0),
        ];
        host.menu(&MenuView {
            title: "DEBUG · TESTS".to_string(),
            pages: "TAB SETTINGS".to_string(),
            key_name: "F2".to_string(),
            status: "Saved: restart the game".to_string(),
            sel: 26,
            rows,
        });
    }

    fn scene_chat<H: Host + ?Sized>(&mut self, host: &mut H, scene: i32, pass: i32) {
        host.badge(&badge_v(1, "Leonida Roleplay", "Alex", "", 38));
        if pass == 0 {
            self.chat.clear();
            self.chat_line("", "Tomas R. joined the server", MIST);
            self.chat_line("Lucia", "heading to the port, race at 10", AQUA);
            self.chat_line("Mateo", "/me waves from the pier", SUNSET);
            self.chat_line(
                "Tomas R.",
                "on my way, I am in Ocean Beach. Somebody bring the fast car, the long bridge is closed and we go around by the highway past the stadium",
                FLAMINGO,
            );
            self.chat_note("ping", "48 ms to 203.0.113.10:7788", AQUA);
            self.chat_note("pos", "1204.5 -3311.2 21.0 · heading 92 (copied)", AQUA);
            self.chat_line("Alex", "give me 2 min", SUN);
            let len = self.chat.len() as u64;
            for (i, line) in self.chat.iter_mut().enumerate() {
                line.born = self.now.wrapping_sub(1000 * (len - i as u64));
            }
        }
        let mut cv = ChatView {
            typing: scene != 14,
            last_edit: self.now,
            ..Default::default()
        };
        if scene == 12 {
            cv.entry = "meet at the port at 10, bring the fast car".to_string();
            cv.cur = cv.entry.len();
            cv.sel_lo = 27;
            cv.sel_hi = cv.entry.len();
            cv.pick = 2;
        } else if scene == 13 {
            cv.entry = "/p".to_string();
            cv.cur = 2;
            cv.hints = vec![
                ChatHint {
                    name: "players".to_string(),
                    args: String::new(),
                    what: "who is in the server, with ids and distances".to_string(),
                    server: false,
                },
                ChatHint {
                    name: "pos".to_string(),
                    args: String::new(),
                    what: "where you are (copied to the clipboard)".to_string(),
                    server: false,
                },
                ChatHint {
                    name: "ping".to_string(),
                    args: String::new(),
                    what: "your ping to the server".to_string(),
                    server: false,
                },
                ChatHint {
                    name: "passive".to_string(),
                    args: "[status]".to_string(),
                    what: "passive mode: nobody can hurt you, you hurt nobody".to_string(),
                    server: true,
                },
                ChatHint {
                    name: "pvp".to_string(),
                    args: "[status]".to_string(),
                    what: "back to PvP".to_string(),
                    server: true,
                },
            ];
            cv.hint_sel = 1;
        }
        let lines: Vec<ChatLine> = self.chat.iter().cloned().collect();
        host.chat_box(&lines, &cv);
        if scene == 14 {
            host.fps_badge(61);
        }
    }

    fn scene_join<H: Host + ?Sized>(&mut self, host: &mut H, scene: i32) {
        let mut v = JoinScreenView {
            phase: 5,
            server: "192.0.2.1:7788".to_string(),
            player: "Alex".to_string(),
            headline: "CONNECTION REFUSED".to_string(),
            detail: "[QBCORE] - Duplicate Rockstar License Found".to_string(),
            progress: 1.0,
            resource_count: 0,
            log: Vec::new(),
        };
        if scene == 23 {
            v.detail = "Your application is still under review. Please check your email for an invitation before joining again.\nReference: 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string();
            v.log = vec![
                "Connecting to 192.0.2.1:7788".to_string(),
                "Sending handshake...".to_string(),
                "Checking application status...".to_string(),
            ];
        }
        host.join_screen(&v);
    }

    fn console_advance(width: i32, height: i32) -> (f32, f32, f32) {
        let unit = height as f32 / 1080.0;
        let u = |v: f32| -> f32 { (v * unit).round() };
        let x = u(16.0);
        let w = width as f32 - u(32.0);
        let stamp_w = 0.5 * u(14.0).round() * 8.0 + u(20.0);
        let text_x = x + u(16.0) + stamp_w;
        let room = (x + w - u(16.0) - text_x).max(u(80.0));
        (room, room - u(14.0), u(18.0))
    }

    fn scene_console<H: Host + ?Sized>(&mut self, host: &mut H, scene: i32, pass: i32) {
        if pass == 0 {
            self.log.push(
                "VI:MP console. help: the commands. resmon: what each resource takes.",
                concore::Level::Reply,
                true,
            );
            self.log.push_plain("scripts: started chat (1 scripts)");
            self.log.push_plain("scripts: started shop (3 scripts)");
            let said = [
                ("shop", "opened by Alex, no error here"),
                ("shop", "warning: the price of 'bandage' is not in config.lua, 10 is used"),
                (
                    "hud",
                    "Test object: { money: 250, job: { name: 'police', grade: 3 }, items: [ 'phone', 'water', 'bandage' ], position: [ -2349.1, -5531.3, 7 ], onDuty: true, license: 'driver', plate: 'VI 1234', vehicle: { model: 'adder', fuel: 62.5, doors: 4 }, partner: null }",
                ),
            ];
            for (res, text) in said {
                self.said(res, text);
            }
            if scene != 20 {
                self.log.push(
                    "script error: [shop] shop/client/main.lua:42: attempt to index a nil value (field 'price')\nstack traceback:\n\tshop/client/main.lua:42: in function 'pay'\n\tshop/client/main.lua:87: in field 'fn'\n\tvimp/prelude.lua:274: in function <vimp/prelude.lua:274>",
                    concore::level_of("script error"),
                    false,
                );
                self.said("garage", "^3 12 cars in the garage");
                self.log.push_plain("nui: [hud] Uncaught TypeError: a is not a function @ https://cfx-nui-hud/html/app.js:14");
                self.log.push("> resmon", concore::Level::Typed, true);
                self.log.push("resmon: on (resmon again: off)", concore::Level::Reply, true);
                self.said("shop", "closed");
            }
        }
        let rows = console_rows(self.width, self.height);
        let (first, rest, indent) = Self::console_advance(self.width, self.height);
        self.view.layout(first, rest, indent, |_| 8.0);
        self.view.sync(&self.log);
        let mut entry = String::new();
        let mut finding = false;
        let mut fit: Vec<String> = Vec::new();
        let last_edit = self.now;
        if scene == 18 {
            entry = "shop".to_string();
            finding = true;
            self.view.filter(concore::Filter {
                text: "shop".to_string(),
                level: concore::Level::Info,
            });
        } else if scene == 19 {
            if pass == 0 {
                self.view.pick(5, rows);
            }
        } else if scene == 20 {
            if pass == 0 {
                self.view.pick(1, rows);
                self.view.turn(rows);
                self.view.pick(-2, rows);
                self.view.turn(rows);
            }
        } else {
            entry = "re".to_string();
            fit = vec!["resmon".to_string()];
        }
        let panel = ConsoleDraw {
            width: self.width,
            height: self.height,
            now: self.now,
            entry,
            finding,
            fit,
            last_edit,
            picked: self.view.picked(),
            picked_text: self.view.picked_text(),
            filter_text: self.view.filter_ref().text.clone(),
            filter_level: self.view.filter_ref().level,
            wanted: self.view.wanted().to_vec(),
            found: self.view.found(),
        };
        host.console(&panel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use vimp_ui::ChatKind;

    struct Mock {
        calls: Vec<String>,
        env: BTreeMap<String, String>,
        files: BTreeMap<String, Vec<u8>>,
        stderr: Vec<String>,
        stdout: Vec<String>,
        colours: Vec<(String, u32)>,
        kit_ok: bool,
        bg_ok: bool,
        save_ok: bool,
        textures: i32,
        tags: Vec<TagView>,
        lists: Vec<(Vec<RowView>, usize, String, String, String)>,
        notices_drawn: Vec<Vec<Notice>>,
        chat_boxes: Vec<(Vec<ChatLine>, ChatView)>,
        badges: Vec<BadgeView>,
        menus: Vec<MenuView>,
        voice_huds: Vec<VoiceView>,
        voice_corners: Vec<VoiceView>,
        fps: Vec<i32>,
        joins: Vec<JoinScreenView>,
        losts: Vec<LostView>,
        consoles: Vec<ConsoleDraw>,
        frames: Vec<(i32, i32, f32, i32)>,
        clears: usize,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                calls: Vec::new(),
                env: BTreeMap::new(),
                files: BTreeMap::new(),
                stderr: Vec::new(),
                stdout: Vec::new(),
                colours: Vec::new(),
                kit_ok: true,
                bg_ok: true,
                save_ok: true,
                textures: 7,
                tags: Vec::new(),
                lists: Vec::new(),
                notices_drawn: Vec::new(),
                chat_boxes: Vec::new(),
                badges: Vec::new(),
                menus: Vec::new(),
                voice_huds: Vec::new(),
                voice_corners: Vec::new(),
                fps: Vec::new(),
                joins: Vec::new(),
                losts: Vec::new(),
                consoles: Vec::new(),
                frames: Vec::new(),
                clears: 0,
            }
        }

        fn args(items: &[&str]) -> Vec<String> {
            items.iter().map(|s| s.to_string()).collect()
        }
    }

    impl Host for Mock {
        fn env(&mut self, name: &str) -> Option<String> {
            self.calls.push(format!("env:{}", name));
            self.env.get(name).cloned()
        }
        fn read_file(&mut self, path: &str) -> Option<Vec<u8>> {
            self.calls.push(format!("read_file:{}", path));
            self.files.get(path).cloned()
        }
        fn stderr(&mut self, line: &str) {
            self.calls.push("stderr".to_string());
            self.stderr.push(line.to_string());
        }
        fn set_colour(&mut self, name: &str, rgb: u32) {
            self.calls.push(format!("set_colour:{}:{:06X}", name, rgb));
            self.colours.push((name.to_string(), rgb));
        }
        fn kit_init(&mut self) -> bool {
            self.calls.push("kit_init".to_string());
            self.kit_ok
        }
        fn create_canvas(&mut self, w: i32, h: i32) {
            self.calls.push(format!("create_canvas:{}:{}", w, h));
        }
        fn set_interpolation(&mut self, high_quality_bicubic: bool) {
            self.calls.push(format!("interp:{}", if high_quality_bicubic { "bicubic" } else { "bilinear" }));
        }
        fn set_pixel_offset_half(&mut self) {
            self.calls.push("pixel_half".to_string());
        }
        fn draw_background(&mut self, path: &str, w: i32, h: i32) -> bool {
            self.calls.push(format!("background:{}:{}:{}", path, w, h));
            self.bg_ok
        }
        fn clear(&mut self, argb: u32) {
            self.calls.push(format!("clear:{:08X}", argb));
            self.clears += 1;
        }
        fn begin_frame(&mut self, w: i32, h: i32, scale: f32, flags: i32) {
            self.calls.push("begin_frame".to_string());
            self.frames.push((w, h, scale, flags));
        }
        fn tag(&mut self, v: &TagView) {
            self.calls.push(format!("tag:{}", v.name));
            self.tags.push(v.clone());
        }
        fn player_list(&mut self, rows: &[RowView], more: usize, title: &str, summary: &str, key: &str) {
            self.calls.push(format!("player_list:{}:{}:{}:{}:{}", rows.len(), more, title, summary, key));
            self.lists.push((rows.to_vec(), more, title.to_string(), summary.to_string(), key.to_string()));
        }
        fn notices(&mut self, list: &[Notice]) {
            self.calls.push(format!("notices:{}", list.len()));
            self.notices_drawn.push(list.to_vec());
        }
        fn chat_box(&mut self, lines: &[ChatLine], v: &ChatView) {
            self.calls.push(format!("chat_box:{}:{:?}:{}", lines.len(), v.typing, v.entry));
            self.chat_boxes.push((lines.to_vec(), v.clone()));
        }
        fn badge(&mut self, v: &BadgeView) {
            self.calls.push(format!("badge:{}:{}", v.link, v.server));
            self.badges.push(v.clone());
        }
        fn menu(&mut self, v: &MenuView) {
            self.calls.push(format!("menu:{}:{}", v.rows.len(), v.sel));
            self.menus.push(v.clone());
        }
        fn voice_hud(&mut self, v: &VoiceView) {
            self.calls.push(format!("voice_hud:{}", v.status));
            self.voice_huds.push(v.clone());
        }
        fn voice_corner(&mut self, v: &VoiceView) {
            self.calls.push(format!("voice_corner:{}", v.status));
            self.voice_corners.push(v.clone());
        }
        fn fps_badge(&mut self, fps: i32) {
            self.calls.push(format!("fps:{}", fps));
            self.fps.push(fps);
        }
        fn join_screen(&mut self, v: &JoinScreenView) {
            self.calls.push(format!("join_screen:{}", v.phase));
            self.joins.push(v.clone());
        }
        fn lost_box(&mut self, v: &LostView) {
            self.calls.push(format!("lost_box:{}:{}", v.left, v.dropped));
            self.losts.push(v.clone());
        }
        fn console(&mut self, v: &ConsoleDraw) {
            self.calls.push(format!("console:{}", v.entry));
            self.consoles.push(v.clone());
        }
        fn save_png(&mut self, path: &str) -> bool {
            self.calls.push(format!("save_png:{}", path));
            self.save_ok
        }
        fn stdout(&mut self, line: &str) {
            self.stdout.push(line.to_string());
        }
        fn textures(&self) -> i32 {
            self.textures
        }
    }

    #[test]
    fn wtoi_and_colour_rules() {
        assert_eq!(wtoi("1920"), 1920);
        assert_eq!(wtoi("  -42abc"), -42);
        assert_eq!(wtoi("+7"), 7);
        assert_eq!(wtoi("abc"), 0);
        assert_eq!(wtoi(""), 0);
        assert_eq!(wtoi("2147483647"), i32::MAX);
        assert_eq!(wtoi("99999999999999999999999"), i32::MAX);
        assert_eq!(wtoi("-99999999999999999999999"), i32::MIN);
        assert_eq!(wtoi("-2147483648"), i32::MIN);
        assert_eq!(colour_argb(0x11223344), 0x44112233);
        assert_eq!(colour_argb(0xFF112233), 0x33FF1122);
        assert_eq!(CLEAR_ARGB, 0xFF3C5A78);
    }

    #[test]
    fn console_rows_geometry() {
        assert_eq!(console_rows(1920, 1080), 18);
        assert_eq!(console_rows(3840, 2160), 18);
        assert_eq!(console_rows(1280, 720), 18);
        assert_eq!(console_rows(320, 240), 17);
    }

    #[test]
    fn run_usage_and_kit_failure() {
        let mut m = Mock::new();
        assert_eq!(run(&mut m, &Mock::args(&["ui_preview", "bg"])), 2);
        assert_eq!(m.stderr, vec![format!("{}\n", USAGE)]);
        assert!(!m.calls.iter().any(|c| c.starts_with("kit_init")));
        let mut m = Mock::new();
        m.kit_ok = false;
        assert_eq!(run(&mut m, &Mock::args(&["ui_preview", "bg", "out.png"])), 1);
        assert!(m.calls.contains(&"kit_init".to_string()));
        assert!(!m.calls.iter().any(|c| c.starts_with("create_canvas")));
    }

    #[test]
    fn run_theme_colours_and_errors() {
        let mut m = Mock::new();
        m.env.insert("VIMP_PREVIEW_THEME".to_string(), "theme.json".to_string());
        m.files.insert(
            "theme.json".to_string(),
            br##"{"colors":{"flamingo":"#00FF00","sand":"#fff","nope":"#000000","aqua":3}}"##.to_vec(),
        );
        let code = run(&mut m, &Mock::args(&["ui_preview", "bg", "out.png", "640", "480", "999"]));
        assert_eq!(code, 0);
        assert_eq!(m.colours, vec![("flamingo".to_string(), 0x00FF00), ("sand".to_string(), 0xFFFFFF)]);
        assert_eq!(m.stderr, vec!["theme: unknown colour nope\n".to_string(), "theme: aqua: not a #RRGGBB colour\n".to_string()]);
        assert!(m.calls.contains(&"create_canvas:640:480".to_string()));
        let mut m = Mock::new();
        m.env.insert("VIMP_PREVIEW_THEME".to_string(), "missing.json".to_string());
        let code = run(&mut m, &Mock::args(&["ui_preview", "bg", "out.png"]));
        assert_eq!(code, 1);
        assert_eq!(
            m.stderr,
            vec![
                "theme: theme.json is not a JSON object\n".to_string(),
                "theme: cannot read missing.json\n".to_string(),
            ]
        );
        assert!(!m.calls.iter().any(|c| c == "kit_init"));
        let mut m = Mock::new();
        m.env.insert("VIMP_PREVIEW_THEME".to_string(), String::new());
        let code = run(&mut m, &Mock::args(&["ui_preview", "bg", "out.png", "100", "200", "999"]));
        assert_eq!(code, 0);
        assert!(m.calls.iter().all(|c| !c.starts_with("read_file")));
    }

    #[test]
    fn run_pass_loop_background_and_save() {
        let mut m = Mock::new();
        m.bg_ok = false;
        let code = run(&mut m, &Mock::args(&["ui_preview", "back.jpg", "o.png", "1280", "720", "2"]));
        assert_eq!(code, 0);
        assert_eq!(m.clears, 12);
        assert_eq!(
            m.calls[0..7],
            [
                "env:VIMP_PREVIEW_THEME".to_string(),
                "kit_init".to_string(),
                "create_canvas:1280:720".to_string(),
                "interp:bicubic".to_string(),
                "background:back.jpg:1280:720".to_string(),
                "clear:FF3C5A78".to_string(),
                "interp:bilinear".to_string(),
            ]
        );
        assert_eq!(m.calls[7], "pixel_half");
        assert_eq!(m.frames.len(), 12);
        assert_eq!(m.frames[0], (1280, 720, 1.0, 100000));
        assert_eq!(m.calls.iter().filter(|c| *c == "background:back.jpg:1280:720").count(), 12);
        assert_eq!(m.calls.iter().filter(|c| *c == "interp:bicubic").count(), 12);
        assert_eq!(m.calls.iter().filter(|c| *c == "interp:bilinear").count(), 12);
        assert_eq!(m.stdout, vec!["saved: 7 textures\n".to_string()]);
        assert_eq!(m.lists.len(), 12);
        assert_eq!(m.lists[0].0.len(), 0);
        assert_eq!(m.lists[0].1, 0);
        assert_eq!(m.lists[0].2, "PLAYERS");
        assert_eq!(m.lists[0].3, "0 near");
        assert_eq!(m.lists[0].4, "F3");
        assert_eq!(m.badges.len(), 12);
        assert_eq!(m.badges[0].link, 2);
        assert_eq!(m.badges[0].server, "190.12.44.7:7788");
        assert_eq!(m.badges[0].name, "Alex");
        assert_eq!(m.badges[0].reason, "server full");
        assert_eq!(m.badges[0].ping, 0);
        let mut m = Mock::new();
        m.save_ok = false;
        let code = run(&mut m, &Mock::args(&["ui_preview", "b", "o.png", "w", "h", "1"]));
        assert_eq!(code, 1);
        assert_eq!(m.stdout, vec!["could not save: 7 textures\n".to_string()]);
        assert_eq!(m.badges[0].link, 0);
        assert_eq!(m.clears, 0);
    }

    #[test]
    fn scene_zero_tags_list_notices_chat() {
        let mut m = Mock::new();
        let code = run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "3840", "2160", "0"]));
        assert_eq!(code, 0);
        assert_eq!(m.tags.len(), 36);
        let c = &m.tags[0];
        assert_eq!(c.name, "Sofia");
        assert_eq!(c.state, "down");
        assert_eq!(c.accent, DANGER);
        assert!(c.down);
        assert_eq!(c.health, 0.0);
        assert_eq!(c.dist, 62.0);
        assert_eq!(c.sx, 1240.0 * 2.0);
        assert_eq!(c.sy, 545.0 * 2.0);
        assert_eq!(c.k, 0.78);
        assert_eq!(c.fade, 0.85);
        let a = &m.tags[1];
        assert_eq!(a.name, "Lucia");
        assert_eq!(a.accent, SAND);
        assert_eq!(a.sx, 606.0 * 2.0);
        assert!(a.typing);
        assert!(!a.talking);
        let b = &m.tags[2];
        assert_eq!(b.name, "Mateo");
        assert_eq!(b.state, "armed");
        assert_eq!(b.accent, SUNSET);
        assert_eq!(b.dist, 5.0);
        let (rows, more, title, summary, key) = &m.lists[0];
        assert_eq!(rows.len(), 8);
        assert_eq!(*more, 42);
        assert_eq!(title, "PLAYERS");
        assert_eq!(summary, "50 online · 5 near");
        assert_eq!(key, "F3");
        assert_eq!(rows[0].name, "Alex");
        assert_eq!(rows[0].state, "you");
        assert!(rows[0].me);
        assert_eq!(rows[0].dist, -1.0);
        assert_eq!(rows[5].name, "TheLongestPlayerNameInLeonida");
        assert_eq!(rows[5].state, "passenger");
        assert_eq!(rows[5].dist, 1200.0);
        assert!(rows[6].away);
        assert_eq!(rows[6].name, "Nico");
        assert_eq!(rows[6].colour, MIST2);
        assert_eq!(rows[6].state, "far");
        assert_eq!(rows[6].health, -1.0);
        assert_eq!(rows[6].dist, -1.0);
        assert_eq!(m.notices_drawn.len(), 12);
        let n0 = &m.notices_drawn[0];
        assert_eq!(n0.len(), 2);
        assert_eq!(n0[0].strong, "");
        assert_eq!(n0[0].rest, "Unstable connection · 212 ms");
        assert_eq!(n0[0].colour, WARN);
        assert_eq!(n0[0].born, u64::MAX - 999);
        assert_eq!(n0[1].strong, "Picked up");
        assert_eq!(n0[1].rest, "Pistol");
        assert_eq!(n0[1].colour, SUN);
        let (lines, cv) = &m.chat_boxes[0];
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].name, "");
        assert_eq!(lines[0].body, "Tomas R. joined the server");
        assert_eq!(lines[0].colour, MIST);
        assert_eq!(lines[0].kind, ChatKind::System);
        assert_eq!(lines[1].name, "Lucia");
        assert_eq!(lines[1].body, "heading to the port, race at 10");
        assert_eq!(lines[1].colour, AQUA);
        assert_eq!(lines[1].kind, ChatKind::Player);
        assert_eq!(lines[3].name, "Tomas R.");
        assert_eq!(lines[3].body, "on my way, I am in Ocean Beach");
        assert_eq!(lines[3].colour, FLAMINGO);
        assert!(cv.typing);
        assert_eq!(cv.entry, "give me 2 min");
        assert_eq!(cv.cur, 13);
        assert_eq!(cv.sel_lo, 13);
        assert_eq!(cv.sel_hi, 13);
        let badge = &m.badges[0];
        assert_eq!(badge.link, 1);
        assert_eq!(badge.server, "Leonida Roleplay");
        assert_eq!(badge.name, "Alex");
        assert_eq!(badge.reason, "");
        assert_eq!(badge.ping, 38);
        assert_eq!(m.calls.iter().filter(|c| c.starts_with("chat_box:4")).count(), 12);
        assert_eq!(m.calls.iter().filter(|c| *c == "tag:Sofia").count(), 12);
    }

    #[test]
    fn menu_scenes_rows_and_fields() {
        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "4"]));
        let menu = &m.menus[4];
        assert_eq!(menu.title, "SETTINGS");
        assert_eq!(menu.key_name, "F2");
        assert_eq!(menu.status, "Saved");
        assert_eq!(menu.pages, "");
        assert_eq!(menu.sel, 1);
        assert_eq!(menu.rows.len(), 11);
        assert_eq!(menu.rows[0].group, "Interface");
        assert_eq!(menu.rows[0].label, "Debug panel");
        assert_eq!(menu.rows[0].hint, "The network and sync panel, top left, and the world marks.");
        assert_eq!(menu.rows[0].toggle, 0);
        assert_eq!(menu.rows[2].level, 0.5);
        assert_eq!(menu.rows[2].value, "150 m");
        assert_eq!(menu.rows[8].label, "Talk");
        assert_eq!(menu.rows[8].toggle, -1);
        assert_eq!(menu.rows[9].level, 4.0 / 7.0);
        assert_eq!(m.voice_huds.len(), 0);

        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "6"]));
        let idle = &m.voice_huds[0];
        assert_eq!(idle.idle, "PUSH N TO TALK");
        assert_eq!(idle.warn, "YOU HEAR YOURSELF (SETTINGS)");
        assert_eq!(idle.status_colour, OK);
        let menu = &m.menus[6];
        assert_eq!(menu.sel, 6);
        assert_eq!(menu.rows.len(), 9);
        assert_eq!(menu.rows[4].label, "Microphone");
        assert_eq!(menu.rows[4].value, "Headset Microphone (Arctis 7 Chat)");
        assert_eq!(menu.rows[6].label, "Microphone level");
        assert_eq!(menu.rows[6].meter, 0.62);
        assert_eq!(menu.rows[6].mark, 0.45);
        assert_eq!(menu.rows[6].hint, "Speak: the bar moves. The tick is where the open microphone starts.");
        assert!(menu.rows[8].button);
        assert_eq!(menu.rows[8].value, "Play");
        assert_eq!(m.badges[0].ping, 38);

        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "10"]));
        assert_eq!(m.lists.len(), 0);
        let menu = &m.menus[10];
        assert_eq!(menu.title, "DEBUG · TESTS");
        assert_eq!(menu.pages, "TAB SETTINGS");
        assert_eq!(menu.key_name, "F2");
        assert_eq!(menu.status, "Saved: restart the game");
        assert_eq!(menu.sel, 26);
        assert_eq!(menu.rows.len(), 33);
        assert_eq!(menu.rows[0].group, "Players and world");
        assert_eq!(menu.rows[26].group, "Outfits");
        assert_eq!(menu.rows[26].label, "Outfit mode");
        assert_eq!(menu.rows[26].value, "0: pool");
        assert_eq!(menu.rows[26].toggle, -1);
        assert_eq!(menu.rows[30].group, "Connection");
        assert_eq!(menu.rows[30].label, "Connection lost after");
        assert_eq!(menu.rows[30].level, 2.0 / 6.0);
        assert_eq!(menu.rows[31].level, 2.0 / 5.0);
        assert_eq!(menu.rows[15].label, "Shot task");
        assert_eq!(menu.rows[15].toggle, 0);
        assert_eq!(menu.rows[32].toggle, 0);
    }

    #[test]
    fn voice_and_corner_scenes() {
        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "5"]));
        assert!(m.tags[0].talking);
        assert!(m.tags[1].talking);
        let (rows, _, _, summary, _) = &m.lists[0];
        assert_eq!(summary, "2 near");
        assert!(rows[0].talking);
        assert!(rows[1].talking);
        assert!(rows[2].talking);
        let v = &m.voice_huds[0];
        assert!(v.talking);
        assert_eq!(v.level, 0.12);
        assert_eq!(v.status, "HEARD BY 2 PLAYERS");
        assert_eq!(v.status_colour, OK);
        assert_eq!(v.talkers, vec!["Lucia".to_string(), "Mateo".to_string()]);
        assert_eq!(v.warn, "");

        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "7"]));
        assert!(!m.tags[0].talking);
        assert!(!m.tags[1].talking);
        let (rows, _, _, _, _) = &m.lists[0];
        assert!(rows[0].talking);
        assert!(!rows[1].talking);
        assert!(!rows[2].talking);
        let v = &m.voice_huds[0];
        assert!(v.talking);
        assert_eq!(v.level, 0.0);
        assert_eq!(v.status, "NO REPLY FROM THE SERVER");
        assert_eq!(v.status_colour, DANGER);
        assert_eq!(v.warn, "THE MICROPHONE HEARS NOTHING");
        assert!(v.talkers.is_empty());

        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "11"]));
        assert_eq!(m.voice_huds.len(), 0);
        let v = &m.voice_corners[0];
        assert!(v.talking);
        assert_eq!(v.level, 0.12);
        assert_eq!(v.status, "HEARD BY 2 PLAYERS");
        assert_eq!(v.status_colour, OK);
        assert_eq!(v.talkers, vec!["Lucia".to_string(), "Mateo".to_string()]);

        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "12"]));
        assert_eq!(m.lists.len(), 0);
        assert_eq!(m.chat_boxes.len(), 0);
        let v = &m.voice_corners[0];
        assert!(!v.talking);
        assert_eq!(v.level, 0.12);
        assert_eq!(v.status, "");
        assert_eq!(v.status_colour, OK);
        assert!(v.talkers.is_empty());
    }

    #[test]
    fn chat_scenes_and_fps_badge() {
        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "13"]));
        let (lines, cv) = &m.chat_boxes[0];
        assert_eq!(lines.len(), 7);
        assert_eq!(lines[0].body, "Tomas R. joined the server");
        assert_eq!(lines[2].kind, ChatKind::Me);
        assert_eq!(lines[2].name, "Mateo");
        assert_eq!(lines[2].body, "/me waves from the pier");
        assert_eq!(lines[4].kind, ChatKind::Note);
        assert_eq!(lines[4].name, "ping");
        assert_eq!(lines[4].body, "48 ms to 203.0.113.10:7788");
        assert_eq!(lines[4].colour, AQUA);
        assert_eq!(lines[5].name, "pos");
        assert_eq!(lines[5].body, "1204.5 -3311.2 21.0 · heading 92 (copied)");
        let len = lines.len() as u64;
        assert_eq!(lines[0].born, 0u64.wrapping_sub(1000 * len));
        assert_eq!(lines[6].born, 0u64.wrapping_sub(1000));
        assert!(cv.typing);
        assert_eq!(cv.last_edit, 0);
        assert_eq!(cv.entry, "/p");
        assert_eq!(cv.cur, 2);
        assert_eq!(cv.hints.len(), 5);
        assert_eq!(cv.hints[0].name, "players");
        assert_eq!(cv.hints[0].what, "who is in the server, with ids and distances");
        assert_eq!(cv.hints[3].name, "passive");
        assert_eq!(cv.hints[3].args, "[status]");
        assert!(cv.hints[3].server);
        assert!(!cv.hints[0].server);
        assert_eq!(cv.hint_sel, 1);
        assert_eq!(m.fps.len(), 0);

        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "14"]));
        let (_, cv) = &m.chat_boxes[0];
        assert!(!cv.typing);
        assert_eq!(cv.entry, "");
        assert!(cv.hints.is_empty());
        assert_eq!(m.fps, vec![61; 12]);
        assert_eq!(m.calls.iter().filter(|c| *c == "fps:61").count(), 12);
        assert_eq!(m.calls.iter().filter(|c| c.starts_with("chat_box:7")).count(), 12);
        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "12"]));
        assert_eq!(m.chat_boxes.len(), 0);
    }

    #[test]
    fn join_lost_and_badge_scenes() {
        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "21"]));
        let j = &m.joins[0];
        assert_eq!(j.phase, 2);
        assert_eq!(j.server, "Leonida Roleplay · 190.12.44.7:7788");
        assert_eq!(j.player, "Alex");
        assert_eq!(j.headline, "DOWNLOADING RESOURCES");
        assert_eq!(j.detail, "sessionmanager/shared.lua");
        assert_eq!(j.progress, 0.54);
        assert_eq!(j.resource_count, 3);
        assert_eq!(j.log.len(), 6);
        assert_eq!(j.log[5], "Downloading hardcap/server.lua");

        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "22"]));
        let j = &m.joins[0];
        assert_eq!(j.phase, 5);
        assert_eq!(j.server, "192.0.2.1:7788");
        assert_eq!(j.headline, "CONNECTION REFUSED");
        assert_eq!(j.detail, "[QBCORE] - Duplicate Rockstar License Found");
        assert_eq!(j.progress, 1.0);
        assert_eq!(j.resource_count, 0);
        assert!(j.log.is_empty());

        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "23"]));
        let j = &m.joins[0];
        assert!(j.detail.starts_with("Your application is still under review."));
        assert!(j.detail.ends_with("0123456789abcdef"));
        assert_eq!(j.log.len(), 3);
        assert_eq!(j.log[2], "Checking application status...");

        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "15"]));
        assert_eq!(m.badges[0].link, 2);
        assert_eq!(m.badges[0].server, "190.12.44.7:7788");
        assert_eq!(m.badges[0].ping, 0);
        let l = &m.losts[0];
        assert_eq!(l.server, "201.188.198.177:7789");
        assert_eq!(l.left, 2);
        assert_eq!(l.frac, 0.12);
        assert!(!l.dropped);
        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "16"]));
        assert!(m.losts[0].dropped);

        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "8"]));
        assert_eq!(m.badges[0].link, 0);
        assert_eq!(m.badges[0].server, "Leonida Roleplay");
        assert_eq!(m.badges[0].reason, "queue: You are number 3 of 12 in the queue.\nallowlist: Checking your account...");
        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "9"]));
        assert_eq!(m.badges[0].link, 3);
        assert!(m.badges[0].reason.starts_with("You are not on the allow list of this server."));
        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "3"]));
        assert_eq!(m.badges[0].link, 3);
        assert_eq!(m.badges[0].server, "190.12.44.7:7788");
        assert_eq!(m.badges[0].reason, "server full");
    }

    #[test]
    fn console_scenes_and_static_state() {
        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "17"]));
        assert_eq!(m.consoles.len(), 12);
        let c = &m.consoles[0];
        assert_eq!(c.width, 1920);
        assert_eq!(c.height, 1080);
        assert_eq!(c.now, 0);
        assert_eq!(c.entry, "re");
        assert!(!c.finding);
        assert_eq!(c.fit, vec!["resmon".to_string()]);
        assert_eq!(c.last_edit, 0);
        assert_eq!(c.found, 12);
        assert!(c.filter_text.is_empty());
        assert_eq!(c.filter_level, concore::Level::Info);
        assert_eq!(m.consoles[11].found, 12);

        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "18"]));
        for (i, c) in m.consoles.iter().enumerate() {
            assert_eq!(c.entry, "shop");
            assert!(c.finding);
            assert!(c.fit.is_empty());
            assert_eq!(c.filter_text, "shop");
            assert_eq!(c.filter_level, concore::Level::Info);
            assert_eq!(c.wanted, vec!["shop".to_string()]);
            assert_eq!(m.consoles[i].entry, "shop");
        }
        assert_eq!(m.consoles[0].found, 5);

        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "19"]));
        let picked = m.consoles[0].picked;
        assert_ne!(picked, 0);
        assert_eq!(m.consoles[0].entry, "");
        assert!(m.consoles[0].fit.is_empty());
        assert_eq!(m.consoles[11].picked, picked);
        assert!(!m.consoles[0].picked_text.is_empty());

        let mut m = Mock::new();
        run(&mut m, &Mock::args(&["ui_preview", "bg", "o.png", "1920", "1080", "20"]));
        let c = &m.consoles[0];
        assert_eq!(c.entry, "");
        assert!(!c.finding);
        assert!(c.fit.is_empty());
        assert_eq!(c.found, 6);
        assert_eq!(m.consoles[11].found, 6);
        assert_eq!(m.consoles[11].picked, c.picked);
        assert!(c.wanted.is_empty());
    }
}
