use crate::own_state;
use crate::wire;

pub const K_SNAPSHOT_CAP: usize = 12288;
pub const K_LINE_X: f32 = 0.012;
pub const K_LINE_SCALE: f32 = 0.017;
pub const K_LINE_STEP: f32 = 0.021;
pub const K_LINE_RGBA: u32 = 0xFFFF_FFE6;
pub const K_RECT_X: f32 = 0.005;
pub const K_RECT_Y: f32 = 0.04;
pub const K_RECT_W: f32 = 0.50;
pub const K_RECT_PAD: f32 = 0.01;
pub const K_RECT_RGBA: u32 = 0x0000_00A8;
pub const K_COL_HEADER: u32 = 0x80FF_FFFF;
pub const K_COL_PENDING: u32 = 0xFF80_80FF;
pub const K_COL_VOICE: u32 = 0x80FF_80FF;
pub const K_COL_MIRROR: u32 = 0xA0FF_A0FF;
pub const K_COL_REMOTE2: u32 = 0xC0C0_C0FF;
pub const K_COL_WORLD_TAG: u32 = 0xFFFF_40FF;
pub const K_COL_YO_TAG: u32 = 0x40FF_FFFF;
pub const K_PENDING_WARN: usize = 20;
pub const K_SNAPSHOT_REMOTE_MARGIN: usize = 64;
pub const K_SNAPSHOT_CLOSE_MARGIN: usize = 4;

pub struct DebugPanel {
    pub shown: bool,
}

impl Default for DebugPanel {
    fn default() -> DebugPanel {
        DebugPanel { shown: true }
    }
}

impl DebugPanel {
    pub fn new() -> DebugPanel {
        DebugPanel { shown: true }
    }
}

pub trait Host {
    fn snapshot_due(&mut self, now: u64) -> bool;
    fn mark_snapshot(&mut self, now: u64);
    fn server_time(&mut self) -> Option<u32>;
    fn emit_snapshot(&mut self, data: &str);
    fn debug_key_pressed(&mut self, key: i32) -> bool;
    fn draw_rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgba: u32);
    fn draw_text(&mut self, text: &str, x: f32, y: f32, size: f32, rgba: u32, align: i32);
    fn world_to_screen(&mut self, w: [f32; 3]) -> Option<(f32, f32)>;
    fn voice_talking(&mut self, id: u16, now: u64) -> bool;
    fn entity_coords(&mut self, ped: u64) -> [f32; 3];
}

#[derive(Clone, Debug, Default)]
pub struct SnapshotRemote {
    pub id: u16,
    pub kind: u8,
    pub spawned: bool,
    pub name: String,
    pub last_err: f32,
    pub poses: usize,
    pub age_ms: i32,
    pub model: u64,
    pub veh_net: u16,
    pub seat: i32,
}

pub struct SnapshotInput<'a> {
    pub now: u64,
    pub my_id: i32,
    pub name: &'a str,
    pub server: &'a str,
    pub rtt_ms: i32,
    pub clock_have: bool,
    pub reliable_pending: usize,
    pub reliable_recv_next: u32,
    pub last_from_server: u64,
    pub sent_weapon: u64,
    pub sent_health: i32,
    pub my_vehicles: usize,
    pub remotes: &'a [SnapshotRemote],
}

#[derive(Clone, Debug, Default)]
pub struct PanelRemote {
    pub id: u16,
    pub kind: u8,
    pub name: String,
    pub state: String,
    pub model: u64,
    pub poses: usize,
    pub age_ms: i32,
    pub last_err: f32,
    pub spawned: bool,
    pub pose: Option<wire::Pose>,
    pub veh_net: u16,
    pub seat: i32,
    pub weapon: u64,
    pub health: Option<i32>,
    pub events_queued: usize,
    pub events_played: i32,
}

pub struct PanelInput<'a> {
    pub now: u64,
    pub me: u64,
    pub debug: bool,
    pub debug_key: i32,
    pub name: &'a str,
    pub my_id: i32,
    pub server: &'a str,
    pub rtt_ms: i32,
    pub clock_have: bool,
    pub reliable_pending: usize,
    pub reliable_recv_next: u32,
    pub last_from_server: u64,
    pub sent_weapon: u64,
    pub sent_health: i32,
    pub my_vehicles: usize,
    pub local_flags: u8,
    pub cal_done: bool,
    pub cal_frames: i32,
    pub jumps: &'a str,
    pub voice_on: bool,
    pub voice_self_talking: bool,
    pub mic_level: f32,
    pub frames_sent: u32,
    pub frames_played: u32,
    pub frames_lost: u32,
    pub voice_script_route: bool,
    pub speakers: &'a [u16],
    pub mirror_line: &'a str,
    pub remotes: &'a [PanelRemote],
    pub tag_height: f32,
}

pub fn pose_age(
    samples_empty: bool,
    local_clock: bool,
    last_t: u32,
    now: u64,
    shared_now: u32,
) -> i32 {
    if samples_empty {
        -1
    } else {
        wire::tdiff(if local_clock { now as u32 } else { shared_now }, last_t)
    }
}

pub fn packed_health(sent_health: i32) -> i32 {
    if sent_health == i32::MIN {
        -1
    } else {
        ((sent_health as u32 & 0xFFFF) as u16 as i16) as i32
    }
}

pub fn masked_weapon(sent_weapon: u64) -> u64 {
    sent_weapon & !(1u64 << 63)
}

pub fn weapon_aiming(sent_weapon: u64) -> bool {
    (sent_weapon >> 63) != 0
}

pub fn last_from_server_ms(now: u64, last_from_server: u64) -> u64 {
    if last_from_server != 0 {
        now.wrapping_sub(last_from_server)
    } else {
        0
    }
}

struct SnapshotBuf {
    data: Vec<u8>,
    n: usize,
}

impl SnapshotBuf {
    fn new() -> SnapshotBuf {
        SnapshotBuf {
            data: vec![0u8; K_SNAPSHOT_CAP],
            n: 0,
        }
    }

    fn write(&mut self, s: &str) -> usize {
        let start = self.n;
        if start < K_SNAPSHOT_CAP {
            let avail = K_SNAPSHOT_CAP - start - 1;
            let bytes = s.as_bytes();
            let k = bytes.len().min(avail);
            self.data[start..start + k].copy_from_slice(&bytes[..k]);
            self.data[start + k] = 0;
        }
        s.len()
    }

    fn put(&mut self, b: u8) {
        if self.n < K_SNAPSHOT_CAP {
            self.data[self.n] = b;
        }
        self.n += 1;
    }
}

pub fn trace_sync_snapshot<H: Host>(host: &mut H, input: &SnapshotInput) {
    if !host.snapshot_due(input.now) {
        return;
    }
    host.mark_snapshot(input.now);
    let srv = host.server_time();
    let mut buf = SnapshotBuf::new();
    let head = format!("{{\"my_id\":{},\"name\":\"", input.my_id);
    buf.n += buf.write(&head);
    if buf.n >= K_SNAPSHOT_CAP {
        return;
    }
    for &c in input.name.as_bytes() {
        if buf.n + 2 >= K_SNAPSHOT_CAP {
            break;
        }
        if c == b'"' || c == b'\\' {
            buf.put(b'\\');
        }
        buf.put(c);
    }
    let recv = input.reliable_recv_next.wrapping_sub(1);
    let last = last_from_server_ms(input.now, input.last_from_server);
    let health = packed_health(input.sent_health);
    let weapon = masked_weapon(input.sent_weapon);
    let header = format!(
        "\",\"server\":\"{}\",\"ping_ms\":{},\"clock_synced\":{},\"t_srv_ms\":{},\"rtt_ms\":{},\"reliable_pending\":{},\"reliable_recv\":{},\"last_from_server_ms\":{},\"weapon\":{},\"health\":{},\"my_vehicles\":{},\"remotes\":[",
        input.server,
        input.rtt_ms,
        if input.clock_have { "true" } else { "false" },
        srv.unwrap_or(0),
        input.rtt_ms,
        input.reliable_pending,
        recv,
        last,
        weapon,
        health,
        input.my_vehicles
    );
    buf.n += buf.write(&header);
    let mut count = 0usize;
    for rm in input.remotes {
        if rm.kind == wire::ENTITY_PED {
            continue;
        }
        if count > 0 {
            buf.put(b',');
        }
        count += 1;
        let entry = format!(
            "{{\"id\":{},\"kind\":{},\"spawned\":{},\"name\":\"{}\",\"last_err\":{:.2},\"poses\":{},\"pose_age_ms\":{},\"model\":\"0x{:X}\",\"veh_net\":{},\"seat\":{}}}",
            rm.id,
            rm.kind,
            if rm.spawned { "true" } else { "false" },
            rm.name,
            rm.last_err,
            rm.poses,
            rm.age_ms,
            rm.model,
            rm.veh_net,
            rm.seat
        );
        buf.n += buf.write(&entry);
        if buf.n >= K_SNAPSHOT_CAP - K_SNAPSHOT_REMOTE_MARGIN {
            break;
        }
    }
    if buf.n < K_SNAPSHOT_CAP - K_SNAPSHOT_CLOSE_MARGIN {
        buf.put(b']');
        buf.put(b'}');
        if buf.n < K_SNAPSHOT_CAP {
            buf.data[buf.n] = 0;
        }
        let data = String::from_utf8_lossy(&buf.data[..buf.n.min(K_SNAPSHOT_CAP)]).into_owned();
        host.emit_snapshot(&data);
    }
}

pub fn line<H: Host>(host: &mut H, y: &mut f32, text: &str, rgba: u32) {
    host.draw_text(text, K_LINE_X, *y, K_LINE_SCALE, rgba, 0);
    *y += K_LINE_STEP;
}

pub fn draw_debug<H: Host>(host: &mut H, panel: &mut DebugPanel, input: &PanelInput) {
    if host.debug_key_pressed(input.debug_key) {
        panel.shown = !panel.shown;
    }
    if !input.debug || !panel.shown {
        return;
    }
    let rows = 10 + input.remotes.len() as i32 * 2;
    host.draw_rect(
        K_RECT_X,
        K_RECT_Y,
        K_RECT_W,
        K_LINE_STEP * rows as f32 + K_RECT_PAD,
        K_RECT_RGBA,
    );
    let mut y = 0.045f32;
    let clock = if input.clock_have { "ok" } else { "not synced" };
    line(
        host,
        &mut y,
        &format!(
            "VI:MP debug  | {} #{} on {} | ping {} ms | clock {} | move: {}",
            input.name, input.my_id, input.server, input.rtt_ms, clock, "lead"
        ),
        K_COL_HEADER,
    );
    let recv = input.reliable_recv_next.wrapping_sub(1);
    let last = last_from_server_ms(input.now, input.last_from_server);
    line(
        host,
        &mut y,
        &format!(
            "reliable lane: {} unacked, {} received | last data from the server {} ms ago",
            input.reliable_pending, recv, last
        ),
        if input.reliable_pending > K_PENDING_WARN {
            K_COL_PENDING
        } else {
            K_LINE_RGBA
        },
    );
    let health = packed_health(input.sent_health);
    let aiming = if weapon_aiming(input.sent_weapon) { " aiming" } else { "" };
    line(
        host,
        &mut y,
        &format!(
            "me: {} | weapon 0x{:X}{} | health {} | my cars {}",
            own_state::flag_text(input.local_flags),
            masked_weapon(input.sent_weapon),
            aiming,
            health,
            input.my_vehicles
        ),
        K_LINE_RGBA,
    );
    let cal = if input.cal_done {
        "calibradas".to_string()
    } else {
        format!("calibrando {}/300 (camina en 3a persona)", input.cal_frames)
    };
    line(host, &mut y, &format!("etiquetas: {}", cal), K_LINE_RGBA);
    line(host, &mut y, &format!("jumps:{}", input.jumps), K_LINE_RGBA);
    let state = if !input.voice_on {
        "off"
    } else if input.voice_self_talking {
        "TALKING"
    } else {
        "quiet"
    };
    let mut who = String::new();
    for &id in input.speakers {
        if host.voice_talking(id, input.now) {
            let name = match input.remotes.iter().find(|r| r.id == id) {
                Some(r) => r.name.clone(),
                None => format!("#{}", id),
            };
            who.push(' ');
            who.push_str(&name);
        }
    }
    let talking = if who.is_empty() { " -".to_string() } else { who };
    let route = if input.voice_script_route {
        "script route"
    } else {
        "proximity"
    };
    line(
        host,
        &mut y,
        &format!(
            "voice: {} | mic {:.3} | sent {}, played {}, made up {} | {} | talking:{}",
            state,
            input.mic_level,
            input.frames_sent,
            input.frames_played,
            input.frames_lost,
            route,
            talking
        ),
        if input.voice_self_talking { K_COL_VOICE } else { K_LINE_RGBA },
    );
    line(host, &mut y, input.mirror_line, K_COL_MIRROR);
    for rm in input.remotes {
        if rm.kind == wire::ENTITY_PED {
            continue;
        }
        let first = format!(
            "{} {} {} | {} | modelo 0x{:X} | poses {} (ultima hace {} ms) | error {:.2} m",
            rm.id,
            if rm.kind == wire::ENTITY_VEHICLE { "car" } else { "player" },
            rm.name,
            rm.state,
            rm.model,
            rm.poses,
            rm.age_ms,
            rm.last_err
        );
        line(
            host,
            &mut y,
            &first,
            if rm.spawned { K_LINE_RGBA } else { K_COL_PENDING },
        );
        let flags = match &rm.pose {
            Some(p) => own_state::flag_text(p.flags),
            None => "-".to_string(),
        };
        let hp = match rm.health {
            Some(h) => h.to_string(),
            None => "-".to_string(),
        };
        let second = format!(
            "     {} | vehicle {} seat {} | weapon 0x{:X} | health {} | events {} queued, {} played",
            flags, rm.veh_net, rm.seat, rm.weapon, hp, rm.events_queued, rm.events_played
        );
        line(host, &mut y, &second, K_COL_REMOTE2);
        if let Some(p) = &rm.pose {
            if let Some((sx, sy)) = host.world_to_screen([p.pos[0], p.pos[1], p.pos[2] + 0.2]) {
                host.draw_text("+", sx, sy, 0.03, K_COL_WORLD_TAG, 1);
            }
        }
    }
    let mut head = host.entity_coords(input.me);
    head[2] += input.tag_height;
    if let Some((sx, sy)) = host.world_to_screen(head) {
        host.draw_text("YO", sx, sy, 0.022, K_COL_YO_TAG, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq)]
    enum Draw {
        Rect(f32, f32, f32, f32, u32),
        Text(String, f32, f32, f32, u32, i32),
    }

    struct Mock {
        due: bool,
        srv: Option<u32>,
        due_calls: Vec<u64>,
        srv_calls: usize,
        marks: Vec<u64>,
        emitted: Vec<String>,
        key: bool,
        keys: Vec<i32>,
        draws: Vec<Draw>,
        screen_calls: Vec<[f32; 3]>,
        screen: Option<(f32, f32)>,
        talking_yes: Vec<u16>,
        talking_calls: Vec<(u16, u64)>,
        head: [f32; 3],
        coords_calls: Vec<u64>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                due: true,
                srv: None,
                due_calls: Vec::new(),
                srv_calls: 0,
                marks: Vec::new(),
                emitted: Vec::new(),
                key: false,
                keys: Vec::new(),
                draws: Vec::new(),
                screen_calls: Vec::new(),
                screen: Some((0.25, 0.75)),
                talking_yes: Vec::new(),
                talking_calls: Vec::new(),
                head: [0.0; 3],
                coords_calls: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn snapshot_due(&mut self, now: u64) -> bool {
            self.due_calls.push(now);
            self.due
        }
        fn mark_snapshot(&mut self, now: u64) {
            self.marks.push(now);
        }
        fn server_time(&mut self) -> Option<u32> {
            self.srv_calls += 1;
            self.srv
        }
        fn emit_snapshot(&mut self, data: &str) {
            self.emitted.push(data.to_string());
        }
        fn debug_key_pressed(&mut self, key: i32) -> bool {
            self.keys.push(key);
            self.key
        }
        fn draw_rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgba: u32) {
            self.draws.push(Draw::Rect(x, y, w, h, rgba));
        }
        fn draw_text(&mut self, text: &str, x: f32, y: f32, size: f32, rgba: u32, align: i32) {
            self.draws.push(Draw::Text(
                text.to_string(),
                x,
                y,
                size,
                rgba,
                align,
            ));
        }
        fn world_to_screen(&mut self, w: [f32; 3]) -> Option<(f32, f32)> {
            self.screen_calls.push(w);
            self.screen
        }
        fn voice_talking(&mut self, id: u16, now: u64) -> bool {
            self.talking_calls.push((id, now));
            self.talking_yes.contains(&id)
        }
        fn entity_coords(&mut self, ped: u64) -> [f32; 3] {
            self.coords_calls.push(ped);
            self.head
        }
    }

    fn snapshot_input<'a>(remotes: &'a [SnapshotRemote]) -> SnapshotInput<'a> {
        SnapshotInput {
            now: 10_000,
            my_id: 7,
            name: "Al \"X\"\\",
            server: "srv.example:2200",
            rtt_ms: 42,
            clock_have: true,
            reliable_pending: 3,
            reliable_recv_next: 11,
            last_from_server: 9_500,
            sent_weapon: (1u64 << 63) | 0x1234,
            sent_health: 90,
            my_vehicles: 2,
            remotes,
        }
    }

    #[test]
    fn trace_sync_snapshot_emits_escaped_json_and_skips_peds() {
        let remotes = vec![
            SnapshotRemote {
                id: 1,
                kind: wire::ENTITY_PED,
                spawned: true,
                name: "Pedy".to_string(),
                last_err: 9.0,
                poses: 2,
                age_ms: 5,
                model: 0x99,
                veh_net: 1,
                seat: 0,
            },
            SnapshotRemote {
                id: 2,
                kind: wire::ENTITY_VEHICLE,
                spawned: true,
                name: "CarA".to_string(),
                last_err: 1.234,
                poses: 5,
                age_ms: -1,
                model: 0xAB8A_9425_D879_B1C4,
                veh_net: 9,
                seat: 0,
            },
            SnapshotRemote {
                id: 4,
                kind: wire::ENTITY_PLAYER,
                spawned: false,
                name: "Bob".to_string(),
                last_err: 0.0,
                poses: 0,
                age_ms: 40,
                model: 1,
                veh_net: 0,
                seat: -1,
            },
        ];
        let input = snapshot_input(&remotes);
        let mut h = Mock::new();
        h.srv = Some(1234);
        trace_sync_snapshot(&mut h, &input);
        assert_eq!(h.due_calls, vec![10_000]);
        assert_eq!(h.srv_calls, 1);
        assert_eq!(h.marks, vec![10_000]);
        assert_eq!(
            h.emitted,
            vec![r#"{"my_id":7,"name":"Al \"X\"\\","server":"srv.example:2200","ping_ms":42,"clock_synced":true,"t_srv_ms":1234,"rtt_ms":42,"reliable_pending":3,"reliable_recv":10,"last_from_server_ms":500,"weapon":4660,"health":90,"my_vehicles":2,"remotes":[{"id":2,"kind":2,"spawned":true,"name":"CarA","last_err":1.23,"poses":5,"pose_age_ms":-1,"model":"0xAB8A9425D879B1C4","veh_net":9,"seat":0},{"id":4,"kind":1,"spawned":false,"name":"Bob","last_err":0.00,"poses":0,"pose_age_ms":40,"model":"0x1","veh_net":0,"seat":-1}]}"#.to_string()]
        );
    }

    #[test]
    fn trace_sync_snapshot_honours_the_due_gate_and_no_server_no_last() {
        let mut h = Mock::new();
        h.due = false;
        let remotes: Vec<SnapshotRemote> = Vec::new();
        let input = SnapshotInput {
            now: 500,
            my_id: 1,
            name: "",
            server: "s",
            rtt_ms: -3,
            clock_have: false,
            reliable_pending: 0,
            reliable_recv_next: 0,
            last_from_server: 0,
            sent_weapon: 0,
            sent_health: i32::MIN,
            my_vehicles: 0,
            remotes: &remotes,
        };
        trace_sync_snapshot(&mut h, &input);
        assert_eq!(h.due_calls, vec![500]);
        assert!(h.marks.is_empty());
        assert_eq!(h.srv_calls, 0);
        assert!(h.emitted.is_empty());

        h.due = true;
        trace_sync_snapshot(&mut h, &input);
        assert_eq!(h.marks, vec![500]);
        assert_eq!(h.srv_calls, 1);
        assert_eq!(
            h.emitted,
            vec![r#"{"my_id":1,"name":"","server":"s","ping_ms":-3,"clock_synced":false,"t_srv_ms":0,"rtt_ms":-3,"reliable_pending":0,"reliable_recv":4294967295,"last_from_server_ms":0,"weapon":0,"health":-1,"my_vehicles":0,"remotes":[]}"#.to_string()]
        );
    }

    #[test]
    fn trace_sync_snapshot_drops_oversized_names_without_emitting() {
        let remotes: Vec<SnapshotRemote> = Vec::new();
        let long = "a".repeat(13_000);
        let input = SnapshotInput {
            now: 5,
            my_id: 1,
            name: &long,
            server: "s",
            rtt_ms: 0,
            clock_have: false,
            reliable_pending: 0,
            reliable_recv_next: 1,
            last_from_server: 0,
            sent_weapon: 0,
            sent_health: 0,
            my_vehicles: 0,
            remotes: &remotes,
        };
        let mut h = Mock::new();
        trace_sync_snapshot(&mut h, &input);
        assert_eq!(h.marks, vec![5]);
        assert!(h.emitted.is_empty());
    }

    #[test]
    fn trace_sync_snapshot_stops_at_the_remote_margin_and_closes_the_json() {
        let mut remotes = Vec::new();
        for i in 0..200u16 {
            remotes.push(SnapshotRemote {
                id: i,
                kind: wire::ENTITY_VEHICLE,
                spawned: true,
                name: format!("c{}", i),
                last_err: 0.0,
                poses: 1,
                age_ms: 2,
                model: 0x10,
                veh_net: i,
                seat: 0,
            });
        }
        let input = SnapshotInput {
            name: "A",
            server: "s",
            ..snapshot_input(&remotes)
        };
        let mut h = Mock::new();
        h.srv = Some(1234);
        trace_sync_snapshot(&mut h, &input);
        assert_eq!(h.emitted.len(), 1);
        let data = &h.emitted[0];
        assert_eq!(data.len(), 12282);
        assert!(data.ends_with("]}"));
        let entries = data.matches("\"id\":").count();
        assert_eq!(entries, 96);
        assert!(data.contains("\"name\":\"c95\""));
        assert!(!data.contains("\"name\":\"c96\""));
    }

    #[test]
    fn packed_fields_and_pose_age_match_the_legacy_layout() {
        assert_eq!(packed_health(i32::MIN), -1);
        assert_eq!(packed_health(90), 90);
        assert_eq!(packed_health(5 | (1 << 16) | (1 << 31)), 5);
        assert_eq!(packed_health(0xFFFF | (1 << 17)), -1);
        assert_eq!(packed_health(0x8001), -32767);

        assert_eq!(masked_weapon((1u64 << 63) | 0x99), 0x99);
        assert_eq!(masked_weapon(0), 0);
        assert!(weapon_aiming(1u64 << 63));
        assert!(!weapon_aiming(0));

        assert_eq!(last_from_server_ms(10_000, 0), 0);
        assert_eq!(last_from_server_ms(10_000, 9_500), 500);
        assert_eq!(last_from_server_ms(3, 5), u64::MAX - 1);

        assert_eq!(pose_age(true, true, 100, 1_100, 50), -1);
        assert_eq!(pose_age(false, true, 100, 1_100, 50), 1_000);
        assert_eq!(pose_age(false, false, 40, 1_100, 50), 10);
        assert_eq!(pose_age(false, false, 60, 1_100, 50), -10);
    }

    #[test]
    fn panel_default_is_visible_and_f11_toggles_before_the_enable_gate() {
        let panel = DebugPanel::default();
        assert!(panel.shown);
        assert!(DebugPanel::new().shown);

        let remotes: Vec<PanelRemote> = Vec::new();
        let speakers: Vec<u16> = Vec::new();
        let mut input = panel_input(&remotes, &speakers);
        let mut panel = DebugPanel::default();
        let mut h = Mock::new();

        input.debug = false;
        h.key = true;
        draw_debug(&mut h, &mut panel, &input);
        assert!(!panel.shown);
        assert!(h.draws.is_empty());
        assert_eq!(h.keys, vec![input.debug_key]);

        h.key = true;
        draw_debug(&mut h, &mut panel, &input);
        assert!(panel.shown);
        assert!(h.draws.is_empty());

        input.debug = true;
        h.key = false;
        draw_debug(&mut h, &mut panel, &input);
        assert!(!h.draws.is_empty());

        h.draws.clear();
        h.key = true;
        draw_debug(&mut h, &mut panel, &input);
        assert!(!panel.shown);
        assert!(h.draws.is_empty());
        h.draws.clear();
        h.key = false;
        draw_debug(&mut h, &mut panel, &input);
        assert!(h.draws.is_empty());
        h.key = true;
        draw_debug(&mut h, &mut panel, &input);
        assert!(panel.shown);
        assert!(!h.draws.is_empty());
    }

    fn panel_remote(id: u16, kind: u8, name: &str) -> PanelRemote {
        PanelRemote {
            id,
            kind,
            name: name.to_string(),
            state: "ok".to_string(),
            model: 0x10,
            poses: 12,
            age_ms: 30,
            last_err: 2.5,
            spawned: true,
            pose: Some(wire::Pose {
                pos: [1.0, 2.0, 3.0],
                heading: 0.0,
                vel: [0.0; 3],
                flags: 0,
                rot: [0.0; 2],
                has_spin: false,
                spin: [0.0; 3],
            }),
            veh_net: 0,
            seat: -1,
            weapon: 0x22,
            health: Some(80),
            events_queued: 3,
            events_played: 7,
        }
    }

    fn panel_input<'a>(remotes: &'a [PanelRemote], speakers: &'a [u16]) -> PanelInput<'a> {
        PanelInput {
            now: 10_000,
            me: 99,
            debug: true,
            debug_key: 0x7A,
            name: "Alice",
            my_id: 5,
            server: "s",
            rtt_ms: 37,
            clock_have: false,
            reliable_pending: 25,
            reliable_recv_next: 1,
            last_from_server: 0,
            sent_weapon: (1u64 << 63) | 0x1F,
            sent_health: i32::MIN,
            my_vehicles: 2,
            local_flags: 2,
            cal_done: false,
            cal_frames: 42,
            jumps: " way4 anim 1 rose 2 of 3",
            voice_on: true,
            voice_self_talking: true,
            mic_level: 0.1234,
            frames_sent: 10,
            frames_played: 20,
            frames_lost: 30,
            voice_script_route: false,
            speakers,
            mirror_line: "mirror: ok",
            remotes,
            tag_height: 0.9,
        }
    }

    fn line_draw(text: &str, y: f32, rgba: u32) -> Draw {
        Draw::Text(text.to_string(), K_LINE_X, y, K_LINE_SCALE, rgba, 0)
    }

    #[test]
    fn draw_debug_lays_out_panel_lines_remotes_tags_and_head_marker() {
        let mut player = panel_remote(2, wire::ENTITY_PLAYER, "Bea");
        player.pose.as_mut().unwrap().flags = 0;
        let mut ped = panel_remote(3, wire::ENTITY_PED, "Npc");
        ped.model = 0x99;
        let mut cab = panel_remote(4, wire::ENTITY_VEHICLE, "Cabby");
        cab.state = "waiting".to_string();
        cab.model = 0xABC;
        cab.poses = 0;
        cab.age_ms = -1;
        cab.last_err = 0.0;
        cab.spawned = false;
        cab.pose = None;
        cab.veh_net = 77;
        cab.seat = 1;
        cab.weapon = 0;
        cab.health = None;
        cab.events_queued = 0;
        cab.events_played = 0;
        let remotes = vec![player, ped, cab];
        let speakers = [2u16, 9, 4];
        let input = panel_input(&remotes, &speakers);
        let mut panel = DebugPanel::default();
        let mut h = Mock::new();
        h.talking_yes = vec![2, 9];
        h.head = [7.0, 8.0, 9.0];

        draw_debug(&mut h, &mut panel, &input);

        let mut y = 0.045f32;
        let mut expected = vec![Draw::Rect(
            K_RECT_X,
            K_RECT_Y,
            K_RECT_W,
            K_LINE_STEP * 16.0 + K_RECT_PAD,
            K_RECT_RGBA,
        )];
        expected.push(line_draw(
            "VI:MP debug  | Alice #5 on s | ping 37 ms | clock not synced | move: lead",
            y,
            K_COL_HEADER,
        ));
        y += K_LINE_STEP;
        expected.push(line_draw(
            "reliable lane: 25 unacked, 0 received | last data from the server 0 ms ago",
            y,
            K_COL_PENDING,
        ));
        y += K_LINE_STEP;
        expected.push(line_draw(
            "me: run | weapon 0x1F aiming | health -1 | my cars 2",
            y,
            K_LINE_RGBA,
        ));
        y += K_LINE_STEP;
        expected.push(line_draw(
            "etiquetas: calibrando 42/300 (camina en 3a persona)",
            y,
            K_LINE_RGBA,
        ));
        y += K_LINE_STEP;
        expected.push(line_draw(
            "jumps: way4 anim 1 rose 2 of 3",
            y,
            K_LINE_RGBA,
        ));
        y += K_LINE_STEP;
        expected.push(line_draw(
            "voice: TALKING | mic 0.123 | sent 10, played 20, made up 30 | proximity | talking: Bea #9",
            y,
            K_COL_VOICE,
        ));
        y += K_LINE_STEP;
        expected.push(line_draw("mirror: ok", y, K_COL_MIRROR));
        y += K_LINE_STEP;
        expected.push(line_draw(
            "2 player Bea | ok | modelo 0x10 | poses 12 (ultima hace 30 ms) | error 2.50 m",
            y,
            K_LINE_RGBA,
        ));
        y += K_LINE_STEP;
        expected.push(line_draw(
            "     still | vehicle 0 seat -1 | weapon 0x22 | health 80 | events 3 queued, 7 played",
            y,
            K_COL_REMOTE2,
        ));
        y += K_LINE_STEP;
        expected.push(Draw::Text(
            "+".to_string(),
            0.25,
            0.75,
            0.03,
            K_COL_WORLD_TAG,
            1,
        ));
        expected.push(line_draw(
            "4 car Cabby | waiting | modelo 0xABC | poses 0 (ultima hace -1 ms) | error 0.00 m",
            y,
            K_COL_PENDING,
        ));
        y += K_LINE_STEP;
        expected.push(line_draw(
            "     - | vehicle 77 seat 1 | weapon 0x0 | health - | events 0 queued, 0 played",
            y,
            K_COL_REMOTE2,
        ));
        expected.push(Draw::Text(
            "YO".to_string(),
            0.25,
            0.75,
            0.022,
            K_COL_YO_TAG,
            1,
        ));

        assert_eq!(h.draws, expected);
        assert_eq!(h.keys, vec![0x7A]);
        assert_eq!(
            h.talking_calls,
            vec![(2, 10_000), (9, 10_000), (4, 10_000)]
        );
        assert_eq!(h.coords_calls, vec![99]);
        assert_eq!(h.screen_calls, vec![[1.0, 2.0, 3.2], [7.0, 8.0, 9.9]]);
    }

    #[test]
    fn draw_debug_skips_world_tags_without_projection_and_handles_quiet_voice() {
        let mut cab = panel_remote(4, wire::ENTITY_VEHICLE, "Cabby");
        cab.pose = None;
        cab.spawned = true;
        cab.health = None;
        let remotes = vec![cab];
        let speakers = [3u16, 4];
        let mut input = panel_input(&remotes, &speakers);
        input.cal_done = true;
        input.voice_on = false;
        input.voice_self_talking = false;
        input.voice_script_route = true;
        input.reliable_pending = 20;
        input.last_from_server = 9_750;
        input.clock_have = true;
        input.sent_health = 55;
        let mut panel = DebugPanel::default();
        let mut h = Mock::new();
        h.screen = None;
        h.talking_yes = vec![4];
        h.head = [1.0, 2.0, 3.0];

        draw_debug(&mut h, &mut panel, &input);

        let texts: Vec<&Draw> = h
            .draws
            .iter()
            .filter(|d| matches!(d, Draw::Text(..)))
            .collect();
        assert_eq!(texts.len(), 9);
        assert_eq!(
            texts[1],
            &line_draw(
                "reliable lane: 20 unacked, 0 received | last data from the server 250 ms ago",
                k_line_y(1),
                K_LINE_RGBA
            )
        );
        assert_eq!(
            texts[3],
            &line_draw("etiquetas: calibradas", k_line_y(3), K_LINE_RGBA)
        );
        assert_eq!(
            texts[5],
            &line_draw(
                "voice: off | mic 0.123 | sent 10, played 20, made up 30 | script route | talking: Cabby",
                k_line_y(5),
                K_LINE_RGBA
            )
        );
        assert_eq!(
            texts[8],
            &line_draw(
                "     - | vehicle 0 seat -1 | weapon 0x22 | health - | events 3 queued, 7 played",
                k_line_y(8),
                K_COL_REMOTE2
            )
        );
        assert!(h
            .draws
            .iter()
            .all(|d| !matches!(d, Draw::Text(t, ..) if t == "+" || t == "YO")));
        assert_eq!(h.screen_calls, vec![[1.0, 2.0, 3.9]]);
        assert_eq!(h.coords_calls, vec![99]);
    }

    fn k_line_y(n: usize) -> f32 {
        let mut y = 0.045f32;
        for _ in 0..n {
            y += K_LINE_STEP;
        }
        y
    }

    #[test]
    fn line_draws_at_the_fixed_column_and_advances_y() {
        let mut h = Mock::new();
        let mut y = 0.1f32;
        line(&mut h, &mut y, "one", K_LINE_RGBA);
        line(&mut h, &mut y, "two", 0x1234_5678);
        assert_eq!(y, 0.1f32 + K_LINE_STEP + K_LINE_STEP);
        assert_eq!(
            h.draws,
            vec![
                Draw::Text("one".to_string(), K_LINE_X, 0.1, K_LINE_SCALE, K_LINE_RGBA, 0),
                Draw::Text(
                    "two".to_string(),
                    K_LINE_X,
                    0.1 + K_LINE_STEP,
                    K_LINE_SCALE,
                    0x1234_5678,
                    0
                ),
            ]
        );
    }
}
