use std::collections::BTreeMap;

use crate::palette::Theme;
use crate::widgets::{RowView, TagView};

pub const MIRROR_ID: u16 = 0xFFFF;
pub const PLAYER_KIND: u8 = 1;
pub const DESIGN_W: f32 = 1920.0;
pub const DESIGN_H: f32 = 1080.0;
pub const MAX_LIST_ROWS: usize = 12;
pub const SHOT_SHOW_MS: u64 = 400;

#[derive(Clone, Debug)]
pub struct HudRemote {
    pub id: u16,
    pub name: String,
    pub kind: u8,
    pub spawned: bool,
    pub pos: [f32; 3],
    pub have_health: bool,
    pub health: i16,
    pub dead: bool,
    pub aiming: bool,
    pub weapon: u64,
    pub veh_net: u16,
    pub seat: i8,
    pub last_shot_local_ms: u64,
    pub talking: bool,
    pub typing: bool,
}

impl Default for HudRemote {
    fn default() -> Self {
        HudRemote {
            id: 0,
            name: String::new(),
            kind: PLAYER_KIND,
            spawned: false,
            pos: [0.0; 3],
            have_health: false,
            health: 0,
            dead: false,
            aiming: false,
            weapon: 0,
            veh_net: 0,
            seat: 0,
            last_shot_local_ms: 0,
            talking: false,
            typing: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cam {
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub fov: f32,
}

pub fn normalize_fov(fov: f32) -> f32 {
    let mut fov = fov;
    if fov > 0.2 && fov < 3.2 {
        fov *= 57.295_78;
    }
    if !(fov > 1.0 && fov < 170.0) {
        fov = 50.0;
    }
    fov
}

impl Cam {
    pub fn new(pos: [f32; 3], rot: [f32; 3], fov: f32) -> Self {
        Cam {
            pos,
            rot,
            fov: normalize_fov(fov),
        }
    }
}

impl Default for Cam {
    fn default() -> Self {
        Cam {
            pos: [0.0; 3],
            rot: [0.0; 3],
            fov: 50.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projection {
    pub yaw_i: usize,
    pub pitch_i: usize,
    pub rad: bool,
    pub yaw_sign: f32,
}

impl Default for Projection {
    fn default() -> Self {
        Projection {
            yaw_i: 2,
            pitch_i: 0,
            rad: true,
            yaw_sign: 1.0,
        }
    }
}

pub fn project_with(
    proj: Projection,
    point: [f32; 3],
    cam_pos: [f32; 3],
    cam_rot: [f32; 3],
    fov: f32,
) -> Option<[f32; 2]> {
    let k = if proj.rad { 1.0 } else { 0.017_453_292 };
    let comp = |index: usize| cam_rot.get(index).copied().unwrap_or(0.0);
    let yaw = comp(proj.yaw_i) * k * proj.yaw_sign;
    let pitch = comp(proj.pitch_i) * k;
    let sin_yaw = yaw.sin();
    let cos_yaw = yaw.cos();
    let sin_pitch = pitch.sin();
    let cos_pitch = pitch.cos();
    let fwd = [
        -sin_yaw * cos_pitch,
        cos_yaw * cos_pitch,
        sin_pitch,
    ];
    let right = [cos_yaw, sin_yaw, 0.0];
    let up = [
        right[1] * fwd[2] - right[2] * fwd[1],
        right[2] * fwd[0] - right[0] * fwd[2],
        right[0] * fwd[1] - right[1] * fwd[0],
    ];
    let d = [
        point[0] - cam_pos[0],
        point[1] - cam_pos[1],
        point[2] - cam_pos[2],
    ];
    let zf = d[0] * fwd[0] + d[1] * fwd[1] + d[2] * fwd[2];
    if zf < 0.2 {
        return None;
    }
    let th = (fov * 0.5 * 0.017_453_292).tan();
    let aspect = 16.0 / 9.0;
    let nx = (d[0] * right[0] + d[1] * right[1] + d[2] * right[2]) / (zf * th * aspect);
    let ny = (d[0] * up[0] + d[1] * up[1] + d[2] * up[2]) / (zf * th);
    let sx = 0.5 + nx * 0.5;
    let sy = 0.5 - ny * 0.5;
    ((0.0..=1.0).contains(&sx) && (0.0..=1.0).contains(&sy)).then_some([sx, sy])
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TagInput<'a> {
    pub now: u64,
    pub me_pos: [f32; 3],
    pub cam: Cam,
    pub projection: Projection,
    pub tag_range: f32,
    pub tag_height: f32,
    pub max_health: i32,
    pub theme: &'a Theme,
}

pub fn state_text(remote: &HudRemote, now: u64, theme: &Theme) -> (&'static str, u32) {
    if remote.have_health && remote.dead {
        return ("down", theme.danger);
    }
    if now.wrapping_sub(remote.last_shot_local_ms) < SHOT_SHOW_MS {
        return ("shooting", theme.sunset);
    }
    if remote.aiming {
        return ("aiming", theme.sunset);
    }
    if remote.veh_net != 0 {
        return (if remote.seat < 0 { "driving" } else { "passenger" }, 0);
    }
    if remote.weapon != 0 {
        return ("armed", theme.sunset);
    }
    ("", 0)
}

pub fn health_of(remote: &HudRemote, max_health: i32) -> f32 {
    if !remote.have_health {
        return -1.0;
    }
    if remote.dead {
        return 0.0;
    }
    if max_health <= 0 {
        return 0.0;
    }
    (f32::from(remote.health) / max_health as f32).clamp(0.0, 1.0)
}

pub fn row_distance(remote: &HudRemote, me_valid: bool, me_pos: [f32; 3]) -> f32 {
    if !remote.spawned || !me_valid {
        return -1.0;
    }
    let dx = remote.pos[0] - me_pos[0];
    let dy = remote.pos[1] - me_pos[1];
    let dz = remote.pos[2] - me_pos[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

pub fn tag_view(remote: &HudRemote, input: &TagInput<'_>) -> Option<TagView> {
    if !input.tag_range.is_finite() || input.tag_range <= 0.0 {
        return None;
    }
    let dx = remote.pos[0] - input.me_pos[0];
    let dy = remote.pos[1] - input.me_pos[1];
    let dz = remote.pos[2] - input.me_pos[2];
    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
    if !dist.is_finite() || dist > input.tag_range {
        return None;
    }
    let head = [remote.pos[0], remote.pos[1], remote.pos[2] + input.tag_height];
    let [sx, sy] = project_with(
        input.projection,
        head,
        input.cam.pos,
        input.cam.rot,
        input.cam.fov,
    )?;
    if sx < -0.1 || sx > 1.1 || sy < -0.1 || sy > 1.1 {
        return None;
    }
    let (state, colour) = state_text(remote, input.now, input.theme);
    let name = if remote.name.is_empty() {
        format!("#{}", remote.id)
    } else {
        remote.name.clone()
    };
    let k = 0.75 + 0.25 * (1.0 - (dist - 5.0) / 60.0).clamp(0.0, 1.0);
    let fade = ((input.tag_range - dist) / (input.tag_range * 0.4)).clamp(0.0, 1.0);
    Some(TagView {
        name,
        state: state.to_string(),
        accent: if colour != 0 { colour } else { input.theme.sand },
        down: remote.have_health && remote.dead,
        health: health_of(remote, input.max_health),
        dist,
        sx: sx * DESIGN_W,
        sy: sy * DESIGN_H,
        k,
        fade,
        talking: remote.talking,
        typing: remote.typing,
    })
}

pub fn tag_order(remotes: &[HudRemote], me_pos: [f32; 3]) -> Vec<u16> {
    let mut order: Vec<(f32, u16)> = remotes
        .iter()
        .filter(|remote| remote.spawned && remote.kind == PLAYER_KIND)
        .map(|remote| {
            let dx = remote.pos[0] - me_pos[0];
            let dy = remote.pos[1] - me_pos[1];
            (dx * dx + dy * dy, remote.id)
        })
        .collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    order.into_iter().map(|(_, id)| id).collect()
}

pub fn shown_count(order: &[u16]) -> usize {
    order.iter().filter(|&&id| id != MIRROR_ID).count()
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListRow {
    pub id: u16,
    pub name: String,
    pub dist: f32,
    pub near: bool,
}

fn lower(text: &str) -> String {
    text.to_ascii_lowercase()
}

pub fn merge_rows(
    seen: Vec<ListRow>,
    roster: &BTreeMap<u16, String>,
    my_id: i32,
) -> Vec<ListRow> {
    let mut out: Vec<ListRow> = seen
        .into_iter()
        .map(|mut row| {
            row.near = true;
            if row.name.is_empty() {
                if let Some(name) = roster.get(&row.id) {
                    row.name = name.clone();
                }
            }
            if row.name.is_empty() {
                row.name = format!("#{}", row.id);
            }
            row
        })
        .collect();
    for (&id, name) in roster {
        if i64::from(id) == i64::from(my_id) || out.iter().any(|row| row.id == id) {
            continue;
        }
        out.push(ListRow {
            id,
            name: if name.is_empty() {
                format!("#{id}")
            } else {
                name.clone()
            },
            dist: -1.0,
            near: false,
        });
    }
    let rank = |row: &ListRow| -> u8 {
        if row.near {
            if row.dist >= 0.0 {
                0
            } else {
                1
            }
        } else {
            2
        }
    };
    out.sort_by(|a, b| {
        let (ra, rb) = (rank(a), rank(b));
        if ra != rb {
            return ra.cmp(&rb);
        }
        if ra == 0 {
            return a.dist.total_cmp(&b.dist);
        }
        if ra == 2 {
            let (la, lb) = (lower(&a.name), lower(&b.name));
            if la != lb {
                return la.cmp(&lb);
            }
        }
        a.id.cmp(&b.id)
    });
    out
}

pub struct ListInput<'a> {
    pub rows: &'a [ListRow],
    pub remotes: &'a [HudRemote],
    pub now: u64,
    pub me_valid: bool,
    pub my_id: i32,
    pub me_name: &'a str,
    pub me_talking: bool,
    pub sent_health: Option<i32>,
    pub max_health: i32,
    pub roster_on: bool,
    pub roster_len: usize,
    pub list_key_vk: i32,
    pub theme: &'a Theme,
}

#[derive(Clone, Debug)]
pub struct ListOutput {
    pub rows: Vec<RowView>,
    pub more: usize,
    pub summary: String,
    pub key: String,
}

pub fn roster_summary(roster_on: bool, roster_len: usize, in_range: usize) -> String {
    if roster_on {
        format!("{roster_len} online \u{00b7} {in_range} near")
    } else {
        format!("{in_range} near")
    }
}

pub fn self_health_ratio(sent_health: Option<i32>, max_health: i32) -> Option<(bool, f32)> {
    let packed = sent_health?;
    let dead = ((packed as u32) >> 16) & 1 != 0;
    let low = (packed & 0xFFFF) as u16 as i16;
    let health = if dead || max_health <= 0 {
        0.0
    } else {
        (f32::from(low) / max_health as f32).clamp(0.0, 1.0)
    };
    Some((dead, health))
}

pub fn player_list_rows(input: &ListInput<'_>) -> ListOutput {
    let mut out: Vec<RowView> = Vec::new();
    if input.me_valid && input.my_id >= 0 {
        let mut me = RowView {
            name: input.me_name.to_string(),
            state: "you".to_string(),
            colour: input.theme.sun,
            me: true,
            talking: input.me_talking,
            ..RowView::default()
        };
        if let Some((_, health)) = self_health_ratio(input.sent_health, input.max_health) {
            me.health = health;
        }
        out.push(me);
    }
    let n = input.rows.len().min(MAX_LIST_ROWS);
    let in_range = input.rows.iter().filter(|row| row.near).count();
    for row in &input.rows[..n] {
        if !row.near {
            out.push(RowView {
                name: row.name.clone(),
                state: "far".to_string(),
                colour: input.theme.mist2,
                away: true,
                ..RowView::default()
            });
            continue;
        }
        let Some(remote) = input.remotes.iter().find(|remote| remote.id == row.id) else {
            continue;
        };
        let (state, colour) = state_text(remote, input.now, input.theme);
        out.push(RowView {
            name: row.name.clone(),
            state: state.to_string(),
            colour: if colour != 0 { colour } else { input.theme.ok },
            down: remote.have_health && remote.dead,
            me: false,
            health: health_of(remote, input.max_health),
            dist: row.dist,
            talking: remote.talking,
            away: false,
        });
    }
    let summary = roster_summary(input.roster_on, input.roster_len, in_range);
    ListOutput {
        rows: out,
        more: input.rows.len() - n,
        summary,
        key: key_ini_name(input.list_key_vk),
    }
}

fn atoi(text: &str) -> i32 {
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

pub fn key_by_name(text: &str) -> i32 {
    let upper = text.trim_matches(' ').to_ascii_uppercase();
    let bytes = upper.as_bytes();
    if bytes.len() == 1 && bytes[0].is_ascii_alphanumeric() {
        return i32::from(bytes[0]);
    }
    if upper == "ENTER" || upper == "RETURN" {
        return 0x0D;
    }
    if upper == "CAPSLOCK" {
        return 0x14;
    }
    if upper == "LALT" || upper == "ALT" {
        return 0xA4;
    }
    if (2..=3).contains(&bytes.len()) && bytes.iter().all(u8::is_ascii_digit) {
        let code = atoi(&upper);
        return if code > 0 && code < 256 { code } else { 0 };
    }
    if upper == "UP" {
        return 0x26;
    }
    if upper == "DOWN" {
        return 0x28;
    }
    if upper == "LEFT" {
        return 0x25;
    }
    if upper == "RIGHT" {
        return 0x27;
    }
    if bytes.len() > 1 && bytes[0] == b'F' {
        let n = atoi(&upper[1..]);
        if (1..=24).contains(&n) {
            return 0x70 + n - 1;
        }
    }
    0
}

pub fn key_ini_name(vk: i32) -> String {
    if vk == 0 {
        return "none".to_string();
    }
    if vk == 0x0D {
        return "Enter".to_string();
    }
    if (0x70..=0x87).contains(&vk) {
        return format!("F{}", vk - 0x70 + 1);
    }
    if (i32::from(b'0')..=i32::from(b'9')).contains(&vk)
        || (i32::from(b'A')..=i32::from(b'Z')).contains(&vk)
    {
        return char::from(vk as u8).to_string();
    }
    if vk == 0x14 {
        return "CAPSLOCK".to_string();
    }
    if vk == 0xA4 {
        return "LALT".to_string();
    }
    match vk {
        0x26 => "UP".to_string(),
        0x28 => "DOWN".to_string(),
        0x25 => "LEFT".to_string(),
        0x27 => "RIGHT".to_string(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::{DANGER, MIST2, SAND, SUN, SUNSET};

    fn theme() -> Theme {
        Theme::default()
    }

    fn remote(id: u16, x: f32) -> HudRemote {
        HudRemote {
            id,
            name: format!("P{id}"),
            spawned: true,
            pos: [0.0, x, 0.0],
            have_health: true,
            health: 80,
            ..HudRemote::default()
        }
    }

    #[test]
    fn keys_round_trip_like_the_legacy_helpers() {
        assert_eq!(key_by_name("f3"), 0x72);
        assert_eq!(key_by_name(" F12 "), 0x7B);
        assert_eq!(key_by_name("enter"), 0x0D);
        assert_eq!(key_by_name("return"), 0x0D);
        assert_eq!(key_by_name("t"), i32::from(b'T'));
        assert_eq!(key_by_name("7"), i32::from(b'7'));
        assert_eq!(key_by_name("capslock"), 0x14);
        assert_eq!(key_by_name("alt"), 0xA4);
        assert_eq!(key_by_name("lalt"), 0xA4);
        assert_eq!(key_by_name("20"), 20);
        assert_eq!(key_by_name("0"), i32::from(b'0'));
        assert_eq!(key_by_name("00"), 0);
        assert_eq!(key_by_name("255"), 255);
        assert_eq!(key_by_name("256"), 0);
        assert_eq!(key_by_name("9999"), 0);
        assert_eq!(key_by_name("up"), 0x26);
        assert_eq!(key_by_name("down"), 0x28);
        assert_eq!(key_by_name("left"), 0x25);
        assert_eq!(key_by_name("right"), 0x27);
        assert_eq!(key_by_name("f0"), 0);
        assert_eq!(key_by_name("f24"), 0x87);
        assert_eq!(key_by_name("f25"), 0);
        assert_eq!(key_by_name(""), 0);
        assert_eq!(key_by_name("ctrl"), 0);

        assert_eq!(key_ini_name(0), "none");
        assert_eq!(key_ini_name(0x0D), "Enter");
        assert_eq!(key_ini_name(0x70), "F1");
        assert_eq!(key_ini_name(0x72), "F3");
        assert_eq!(key_ini_name(0x87), "F24");
        assert_eq!(key_ini_name(i32::from(b'A')), "A");
        assert_eq!(key_ini_name(i32::from(b'5')), "5");
        assert_eq!(key_ini_name(0x14), "CAPSLOCK");
        assert_eq!(key_ini_name(0xA4), "LALT");
        assert_eq!(key_ini_name(0x26), "UP");
        assert_eq!(key_ini_name(0x28), "DOWN");
        assert_eq!(key_ini_name(0x25), "LEFT");
        assert_eq!(key_ini_name(0x27), "RIGHT");
        assert_eq!(key_ini_name(33), "33");
    }

    #[test]
    fn camera_fov_normalises_radians_degrees_and_bad_values() {
        assert!((normalize_fov(0.9) - 0.9 * 57.295_78).abs() < 1e-3);
        assert_eq!(normalize_fov(50.0), 50.0);
        assert_eq!(normalize_fov(0.1), 50.0);
        assert_eq!(normalize_fov(200.0), 50.0);
        assert_eq!(normalize_fov(f32::NAN), 50.0);
        let cam = Cam::new([1.0, 2.0, 3.0], [0.0; 3], 1.0);
        assert!((cam.fov - 57.295_78).abs() < 1e-3);
    }

    #[test]
    fn projection_matches_the_legacy_formula_and_rejects_behind_camera() {
        let proj = Projection::default();
        let cam_pos = [0.0, 0.0, 0.0];
        let rot = [0.0, 0.0, 0.0];
        let center = project_with(proj, [0.0, 10.0, 0.0], cam_pos, rot, 50.0).unwrap();
        assert!((center[0] - 0.5).abs() < 1e-6);
        assert!((center[1] - 0.5).abs() < 1e-6);
        assert!(project_with(proj, [0.0, -10.0, 0.0], cam_pos, rot, 50.0).is_none());
        assert!(project_with(proj, [0.0, 0.0, 0.0], cam_pos, rot, 50.0).is_none());
        assert!(project_with(proj, [0.0, 10.0, 100.0], cam_pos, rot, 50.0).is_none());
        let left = project_with(proj, [-2.0, 10.0, 0.0], cam_pos, rot, 50.0).unwrap();
        assert!(left[0] < 0.5 && (left[1] - 0.5).abs() < 1e-6);
        let up = project_with(proj, [0.0, 10.0, 2.0], cam_pos, rot, 50.0).unwrap();
        assert!((up[0] - 0.5).abs() < 1e-6 && up[1] < 0.5);
    }

    #[test]
    fn state_text_follows_legacy_priority_and_colours() {
        let t = theme();
        let mut r = HudRemote::default();
        assert_eq!(state_text(&r, 1000, &t), ("", 0));
        r.weapon = 9;
        assert_eq!(state_text(&r, 1000, &t), ("armed", SUNSET));
        r.veh_net = 5;
        r.seat = -1;
        assert_eq!(state_text(&r, 1000, &t), ("driving", 0));
        r.seat = 2;
        assert_eq!(state_text(&r, 1000, &t), ("passenger", 0));
        r.aiming = true;
        assert_eq!(state_text(&r, 1000, &t), ("aiming", SUNSET));
        r.last_shot_local_ms = 900;
        assert_eq!(state_text(&r, 1000, &t), ("shooting", SUNSET));
        assert_eq!(state_text(&r, 1300, &t), ("aiming", SUNSET));
        r.have_health = true;
        r.dead = true;
        assert_eq!(state_text(&r, 1000, &t), ("down", DANGER));
    }

    #[test]
    fn health_ratio_handles_unknown_dead_and_clamping() {
        let mut r = HudRemote::default();
        assert_eq!(health_of(&r, 100), -1.0);
        r.have_health = true;
        r.health = 150;
        assert_eq!(health_of(&r, 100), 1.0);
        r.health = 40;
        assert_eq!(health_of(&r, 100), 0.4);
        r.dead = true;
        assert_eq!(health_of(&r, 100), 0.0);
        r.health = -10;
        r.dead = false;
        assert_eq!(health_of(&r, 100), 0.0);
    }

    #[test]
    fn tag_view_projects_scales_fades_and_rejects_out_of_range() {
        let t = theme();
        let r = remote(7, 10.0);
        let input = TagInput {
            now: 1000,
            me_pos: [0.0; 3],
            cam: Cam::default(),
            projection: Projection::default(),
            tag_range: 150.0,
            tag_height: 1.0,
            max_health: 100,
            theme: &t,
        };
        let v = tag_view(&r, &input).unwrap();
        assert_eq!(v.name, "P7");
        assert_eq!(v.state, "");
        assert_eq!(v.accent, SAND);
        assert!(v.health > 0.79 && v.health < 0.81);
        assert!((v.dist - 10.0).abs() < 1e-5);
        assert!((v.sx - 960.0).abs() < 1e-3);
        assert!(v.sy > 0.0 && v.sy < 540.0);
        assert!((v.k - (0.75 + 0.25 * (1.0 - 5.0 / 60.0))).abs() < 1e-6);
        assert!((v.fade - 1.0).abs() < 1e-6);
        assert!(!v.talking && !v.typing);

        let far = remote(8, 200.0);
        assert!(tag_view(&far, &input).is_none());
        let mut near_edge = remote(9, 120.0);
        near_edge.pos = [40.0, 120.0, 0.0];
        let edge = tag_view(&near_edge, &input).unwrap();
        let dist = 126.4911;
        assert!((edge.dist - dist).abs() < 1e-3);
        let expect_k = 0.75 + 0.25 * (1.0 - (dist - 5.0) / 60.0).clamp(0.0, 1.0);
        let expect_fade = ((150.0 - dist) / 60.0).clamp(0.0, 1.0);
        assert!((edge.k - expect_k).abs() < 1e-5);
        assert!((edge.fade - expect_fade).abs() < 1e-5);

        let mut unnamed = remote(12, 8.0);
        unnamed.name.clear();
        unnamed.dead = true;
        unnamed.have_health = true;
        unnamed.talking = true;
        unnamed.typing = true;
        let view = tag_view(&unnamed, &input).unwrap();
        assert_eq!(view.name, "#12");
        assert_eq!(view.state, "down");
        assert_eq!(view.accent, DANGER);
        assert!(view.down);
        assert_eq!(view.health, 0.0);
        assert!(view.talking && view.typing);
    }

    #[test]
    fn tag_order_sorts_far_first_2d_and_counts_non_mirror() {
        let mut a = remote(1, 5.0);
        a.pos = [5.0, 0.0, 0.0];
        let mut b = remote(2, 20.0);
        b.pos = [20.0, 0.0, 0.0];
        let mut c = remote(MIRROR_ID, 10.0);
        c.pos = [0.0, 100.0, 0.0];
        let mut not_spawned = remote(3, 50.0);
        not_spawned.spawned = false;
        let mut not_player = remote(4, 60.0);
        not_player.kind = 2;
        let order = tag_order(&[a, b, c, not_spawned, not_player], [0.0; 3]);
        assert_eq!(order, vec![MIRROR_ID, 2, 1]);
        assert_eq!(shown_count(&order), 2);
    }

    #[test]
    fn rows_merge_names_sort_and_skip_self() {
        let mut roster = BTreeMap::new();
        roster.insert(1u16, "Zed".to_string());
        roster.insert(2u16, "Amy".to_string());
        roster.insert(3u16, "bob".to_string());
        roster.insert(4u16, "Sam".to_string());
        roster.insert(10u16, "Me".to_string());
        let seen = vec![
            ListRow { id: 3, name: String::new(), dist: -1.0, near: true },
            ListRow { id: 1, name: String::new(), dist: 50.0, near: true },
            ListRow { id: 4, name: "SamLocal".into(), dist: 10.0, near: true },
        ];
        let rows = merge_rows(seen, &roster, 10);
        let ids: Vec<u16> = rows.iter().map(|r| r.id).collect();
        assert_eq!(ids, vec![4, 1, 3, 2]);
        assert_eq!(rows[0].name, "SamLocal");
        assert_eq!(rows[1].name, "Zed");
        assert_eq!(rows[2].name, "bob");
        assert_eq!(rows[3].name, "Amy");
        assert!(!rows[3].near && rows[3].dist == -1.0);
        assert!(rows[0].near && rows[1].near && rows[2].near);
    }

    #[test]
    fn player_list_rows_build_self_far_near_summary_and_cap() {
        let t = theme();
        let mut remotes = vec![
            remote(1, 5.0),
            remote(2, 10.0),
        ];
        remotes[0].talking = true;
        remotes[0].weapon = 7;
        remotes[1].dead = true;
        remotes[1].have_health = true;
        remotes[1].name = "Bob".into();
        let mut rows_list: Vec<ListRow> = (0..14)
            .map(|i| {
                let id = i as u16 + 1;
                ListRow {
                    id,
                    name: format!("P{id}"),
                    dist: if i == 0 { 5.0 } else { -1.0 },
                    near: i == 0 || i == 1,
                }
            })
            .collect();
        rows_list[0].name = "Ana".into();
        rows_list[1].name = "Bob".into();
        rows_list[2].name = "Far".into();
        let input = ListInput {
            rows: &rows_list,
            remotes: &remotes,
            now: 1000,
            me_valid: true,
            my_id: 9,
            me_name: "Me",
            me_talking: false,
            sent_health: Some(0x0000_0032),
            max_health: 100,
            roster_on: true,
            roster_len: 20,
            list_key_vk: 0x72,
            theme: &t,
        };
        let out = player_list_rows(&input);
        assert_eq!(out.rows.len(), 13);
        let me = &out.rows[0];
        assert_eq!((me.name.as_str(), me.state.as_str(), me.me), ("Me", "you", true));
        assert_eq!(me.colour, SUN);
        assert!((me.health - 0.5).abs() < 1e-6);
        let near = &out.rows[1];
        assert_eq!((near.name.as_str(), near.state.as_str()), ("Ana", "armed"));
        assert_eq!(near.colour, SUNSET);
        assert!(near.talking);
        assert!((near.dist - 5.0).abs() < 1e-6);
        let dead = &out.rows[2];
        assert_eq!(dead.state, "down");
        assert_eq!(dead.colour, DANGER);
        assert!(dead.down);
        assert_eq!(dead.health, 0.0);
        let far = &out.rows[3];
        assert_eq!((far.state.as_str(), far.away, far.colour), ("far", true, MIST2));
        assert_eq!(far.health, -1.0);
        assert_eq!(far.dist, -1.0);
        assert_eq!(out.more, 2);
        assert_eq!(out.summary, "20 online \u{00b7} 2 near");
        assert_eq!(out.key, "F3");

        let no_roster = ListInput {
            roster_on: false,
            roster_len: 0,
            sent_health: None,
            me_valid: true,
            my_id: 9,
            me_name: "Me",
            rows: &rows_list[..2],
            ..input
        };
        let out = player_list_rows(&no_roster);
        assert_eq!(out.rows.len(), 3);
        assert_eq!(out.more, 0);
        assert_eq!(out.summary, "2 near");
        assert_eq!(out.rows[0].name, "Me");
        assert_eq!(out.rows[0].health, -1.0);
    }

    #[test]
    fn self_health_packed_bits_and_dead_zero() {
        assert_eq!(self_health_ratio(None, 100), None);
        assert_eq!(self_health_ratio(Some(50), 100), Some((false, 0.5)));
        let dead = (1i32 << 16) | 90;
        assert_eq!(self_health_ratio(Some(dead), 100), Some((true, 0.0)));
        assert_eq!(self_health_ratio(Some(250), 100), Some((false, 1.0)));
    }
}
