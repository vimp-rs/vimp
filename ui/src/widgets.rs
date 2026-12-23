use std::collections::VecDeque;
use std::f32::consts::PI;

use crate::draw::{lean, Painter};
use crate::palette::{Align, Font, TextStyle, Theme, SAND};
use crate::text::{fit_to, metres, plain_wrap, short_join_path, upper, wrap};

pub const PLATE_A: f32 = 0.78;
pub const NOTICE_MS: u64 = 5000;
pub const NOTICE_FADE: u64 = 400;
pub const CHAT_MS: u64 = 14000;
pub const CHAT_KEPT: usize = 200;

pub fn logo_width(p: &Painter, size: f32) -> f32 {
    let px = (size.round() as i32).max(8);
    (p.measure("VI", px as f32, Font::BlackIt, 0)
        + p.measure("MP", px as f32, Font::BlackIt, 0)
        + px as f32 * 0.37)
        .ceil()
}

pub fn logo(p: &mut Painter, x: f32, y: f32, size: f32, rgb: u32, mono: bool, a: f32) -> f32 {
    let px = (size.round() as i32).max(8);
    let vi = p.measure("VI", px as f32, Font::BlackIt, 0);
    let mp = p.measure("MP", px as f32, Font::BlackIt, 0);
    let d = (px as f32 * 0.17).round();
    let gap_l = px as f32 * 0.07;
    let gap_r = px as f32 * 0.09;
    let sk = lean(d);
    let adv = (vi + gap_l + d + sk + gap_r + mp).ceil();
    let x = x.round();
    let y = y.round();
    p.text("VI", x, y, TextStyle::new(size, Font::BlackIt, rgb).alpha(a).no_shadow());
    p.text("MP", x + vi + gap_l + d + sk + gap_r, y, TextStyle::new(size, Font::BlackIt, rgb).alpha(a).no_shadow());
    let dx = x + vi + gap_l;
    let mid = px as f32 * 0.61;
    let gap = px as f32 * 0.15;
    let y1 = (mid - gap / 2.0 - d).round() + y;
    let y2 = (mid + gap / 2.0).round() + y;
    let top_rgb = if mono { rgb } else { p.theme.flamingo };
    let low_rgb = if mono { rgb } else { p.theme.aqua };
    if let Some(color) = {
        let c = crate::palette::Color::rgba(top_rgb, a);
        c.is_visible().then_some(c)
    } {
        p.list.push(crate::draw::DrawOp::Quad {
            points: [
                [dx + sk + sk * 0.6, y1],
                [dx + sk + sk * 0.6 + d, y1],
                [dx + sk * 0.6 + d, y1 + d],
                [dx + sk * 0.6, y1 + d],
            ],
            color,
        });
    }
    if let Some(color) = {
        let c = crate::palette::Color::rgba(low_rgb, a);
        c.is_visible().then_some(c)
    } {
        p.list.push(crate::draw::DrawOp::Quad {
            points: [[dx + sk, y2], [dx + sk + d, y2], [dx + d, y2 + d], [dx, y2 + d]],
            color,
        });
    }
    adv
}

pub fn typing_dots(p: &mut Painter, right: f32, bottom: f32, h: f32, a: f32) {
    let d = (h * 0.22).round().max(2.0);
    let gap = (d * 0.8).round().max(2.0);
    let pad = (h * 0.34).round();
    let w = 3.0 * d + 2.0 * gap + 2.0 * pad;
    let x = (right - w).round();
    let y = (bottom - h).round();
    let (night0, sand) = (p.theme.night0, p.theme.sand);
    p.rect(x, y, w, h, night0, PLATE_A * a);
    let strip = (h * 0.08).round().max(1.0);
    p.rect(x, y + h - strip, w, strip, sand, a);
    for i in 0..3 {
        let ph = ((p.now + i as u64 * 180) % 900) as f32 / 900.0;
        let lift = if ph < 0.35 { ((ph / 0.35 * PI).sin() * d * 0.7).round() } else { 0.0 };
        p.rect(
            x + pad + i as f32 * (d + gap),
            (y + (h - d) / 2.0 - lift).round(),
            d,
            d,
            sand,
            a * if lift > 0.0 { 1.0 } else { 0.6 },
        );
    }
}

pub fn voice_bars(p: &mut Painter, x: f32, cy: f32, h: f32, rgb: u32, a: f32, seed: u32) -> f32 {
    let bw = (h * 0.2).round().max(2.0);
    let gap = (h * 0.13).round().max(1.0);
    for i in 0..3u64 {
        let ph = ((p.now + u64::from(seed) * 97 + i * 211) % 700) as f32 / 700.0 * std::f32::consts::TAU;
        let bh = (h * (0.35 + 0.65 * (ph + i as f32).sin().abs())).round();
        p.rect(x + i as f32 * (bw + gap), (cy - bh / 2.0).round(), bw, bh, rgb, a);
    }
    3.0 * bw + 2.0 * gap
}

#[derive(Clone, Debug)]
pub struct TagView {
    pub name: String,
    pub state: String,
    pub accent: u32,
    pub down: bool,
    pub health: f32,
    pub dist: f32,
    pub sx: f32,
    pub sy: f32,
    pub k: f32,
    pub fade: f32,
    pub talking: bool,
    pub typing: bool,
}

impl Default for TagView {
    fn default() -> Self {
        TagView {
            name: String::new(),
            state: String::new(),
            accent: SAND,
            down: false,
            health: -1.0,
            dist: 0.0,
            sx: 0.0,
            sy: 0.0,
            k: 1.0,
            fade: 1.0,
            talking: false,
            typing: false,
        }
    }
}

pub fn tag(p: &mut Painter, v: &TagView) {
    let k = v.k;
    let a = v.fade;
    let unit_scale = p.view.unit();
    let u = unit_scale;
    let unit = |v: f32| (v * unit_scale).round();
    let step = |s: f32| ((s / 2.0).round() * 2.0).max(8.0);
    let name_size = step(25.0 * u * k);
    let sub_size = step(15.0 * u * k);
    let ph = (name_size * 1.36).round();
    let pad_x = (name_size * 0.56).round();
    let edge = (name_size * 0.24).round().max(3.0);
    let name_w = p.measure(&v.name, name_size, Font::Bold, 0);
    let pw = name_w + 2.0 * pad_x + lean(ph);
    let bar_h = if v.health >= 0.0 { (4.0 * u * k).round().max(2.0) } else { 0.0 };
    let gap = (2.0 * u * k).round().max(1.0);
    let st = upper(&v.state);
    let d = metres(v.dist);
    let track = 110;
    let st_w = if st.is_empty() { 0.0 } else { p.measure(&st, sub_size, Font::Bold, track) };
    let sep_w = if st.is_empty() { 0.0 } else { p.measure(" · ", sub_size, Font::Bold, 0) };
    let d_w = p.measure(&d, sub_size, Font::Bold, 40);
    let sub_pad = (sub_size * 0.5).round();
    let sub_h = (sub_size * 1.3).round();
    let sub_w = st_w + sep_w + d_w + 2.0 * sub_pad;
    let total = ph + if bar_h > 0.0 { gap + bar_h } else { 0.0 } + gap + sub_h;
    let x = (v.sx - pw / 2.0).round();
    let y = (v.sy - total).round();
    let (night0, aqua, accent, down, sand, mist) = (p.theme.night0, p.theme.aqua, v.accent, v.down, p.theme.sand, p.theme.mist);
    p.plate(x + edge * 0.5, y, pw - edge * 0.5, ph, night0, PLATE_A * a);
    p.slant(x - lean(ph) * 0.5, y, edge + lean(ph), ph, if v.talking { aqua } else { accent }, a);
    if v.talking {
        let bh = (ph * 0.62).round();
        let bw = 3.0 * (bh * 0.2).round().max(2.0) + 2.0 * (bh * 0.13).round().max(1.0);
        let bx = x - lean(ph) * 0.5 - unit(8.0) * k - bw;
        voice_bars(p, bx, y + ph / 2.0, bh, aqua, a, v.name.len() as u32);
    }
    p.text(
        &v.name,
        x + edge + pad_x,
        y + (ph - name_size * 1.2) / 2.0,
        TextStyle::new(name_size, Font::Bold, if down { p.theme.danger } else { sand }).alpha(a),
    );
    if v.typing {
        typing_dots(p, x + pw - lean(ph) * 0.5, y - (3.0 * u * k).round().max(2.0), (ph * 0.62).round(), a);
    }
    let mut yy = y + ph;
    if bar_h > 0.0 {
        yy += gap;
        let bw = pw - lean(ph);
        p.rect(x, yy, bw, bar_h, 0xFFFFFF, 0.24 * a);
        let hp = v.health.clamp(0.0, 1.0);
        p.rect(x, yy, (bw * hp).round(), bar_h, Theme::health_colour(p.theme, v.health), a);
        yy += bar_h;
    }
    yy += gap;
    let sx0 = (v.sx - sub_w / 2.0).round();
    p.rect(sx0, yy, sub_w, sub_h, night0, 0.62 * a);
    let mut tx = sx0 + sub_pad;
    let ty = yy + (sub_h - sub_size * 1.2) / 2.0;
    if !st.is_empty() {
        tx += p.text(&st, tx, ty, TextStyle::new(sub_size, Font::Bold, accent).alpha(a).no_shadow().track(track));
        tx += p.text(" · ", tx, ty, TextStyle::new(sub_size, Font::Bold, mist).alpha(a).no_shadow());
    }
    p.text(&d, tx, ty, TextStyle::new(sub_size, Font::Bold, sand).alpha(a).no_shadow().track(40));
}

#[derive(Clone, Debug)]
pub struct RowView {
    pub name: String,
    pub state: String,
    pub colour: u32,
    pub down: bool,
    pub me: bool,
    pub health: f32,
    pub dist: f32,
    pub talking: bool,
    pub away: bool,
}

impl Default for RowView {
    fn default() -> Self {
        RowView {
            name: String::new(),
            state: String::new(),
            colour: crate::palette::OK,
            down: false,
            me: false,
            health: -1.0,
            dist: -1.0,
            talking: false,
            away: false,
        }
    }
}

pub fn player_list(
    p: &mut Painter,
    rows: &[RowView],
    more: usize,
    title: &str,
    summary: &str,
    key_name: &str,
) {
    let unit_scale = p.view.unit();
    let unit = |v: f32| (v * unit_scale).round();
    let w = unit(430.0);
    let pad = unit(14.0);
    let row_h = unit(31.0);
    let x = p.view.width as f32 - unit(24.0) - w;
    let y = unit(40.0);
    let band = unit(4.0);
    let head_h = unit(46.0);
    let foot_h = if more > 0 { unit(30.0) } else { unit(8.0) };
    let body_rows = if rows.is_empty() { 1 } else { rows.len() } as f32;
    let h = band + head_h + body_rows * row_h + foot_h;
    let (night0, sand, mist, mist2, ok, sun) =
        (p.theme.night0, p.theme.sand, p.theme.mist, p.theme.mist2, p.theme.ok, p.theme.sun);
    p.rect(x, y, w, h, night0, PLATE_A);
    p.stripe(x, y, w, band, 1.0);
    let ty = y + band;
    p.text(title, x + pad, ty + unit(7.0), TextStyle::new(unit(26.0), Font::BlackIt, sand).no_shadow());
    let mut right = x + w - pad;
    if !key_name.is_empty() {
        let kw = p.measure(key_name, unit(15.0), Font::Bold, 60) + unit(10.0);
        p.rect(right - kw, ty + unit(14.0), kw, unit(19.0), mist, 1.0);
        p.text(
            key_name,
            right - kw / 2.0,
            ty + unit(14.0),
            TextStyle::new(unit(15.0), Font::Bold, night0).align(Align::Center).no_shadow().track(60),
        );
        right -= kw + unit(8.0);
    }
    p.text(
        &upper(summary),
        right,
        ty + unit(13.0),
        TextStyle::new(unit(16.0), Font::Semi, mist).align(Align::Right).no_shadow().track(80),
    );
    let mut ry = ty + head_h;
    if rows.is_empty() {
        p.text(
            "Nobody near yet",
            x + pad,
            ry + unit(4.0),
            TextStyle::new(unit(18.0), Font::Semi, mist).no_shadow(),
        );
    }
    let col_dist = unit(58.0);
    let col_bar = unit(62.0);
    let g = unit(10.0);
    for (i, r) in rows.iter().enumerate() {
        if i % 2 == 1 {
            p.rect(x, ry, w, row_h, 0xFFFFFF, 0.04);
        }
        let cy = ry + row_h / 2.0;
        if r.talking {
            voice_bars(p, x + pad - unit(1.0), cy, unit(14.0), p.theme.aqua, 1.0, i as u32);
        } else {
            p.dot(x + pad + unit(4.0), cy, unit(8.0), r.colour, 1.0);
        }
        let mut rx = x + w - pad;
        if r.dist >= 0.0 {
            p.text(
                &metres(r.dist),
                rx,
                cy - unit(17.0) * 0.62,
                TextStyle::new(unit(17.0), Font::Semi, mist).align(Align::Right).no_shadow().track(20),
            );
        }
        rx -= col_dist;
        if r.health >= 0.0 {
            p.rect(rx - col_bar, cy - unit(2.0), col_bar, unit(4.0), 0xFFFFFF, 0.18);
            let hp = r.health.clamp(0.0, 1.0);
            p.rect(
                rx - col_bar,
                cy - unit(2.0),
                (col_bar * hp).round(),
                unit(4.0),
                Theme::health_colour(p.theme, r.health),
                1.0,
            );
        }
        rx -= col_bar + g;
        let mut st_w = 0.0;
        if !r.state.is_empty() {
            let st = upper(&r.state);
            let c = if r.colour == ok || r.colour == sun { mist } else { r.colour };
            st_w = p.text(
                &st,
                rx,
                cy - unit(14.0) * 0.62,
                TextStyle::new(unit(14.0), Font::Bold, c).align(Align::Right).no_shadow().track(100),
            ) + g;
        }
        let nx = x + pad + unit(24.0);
        let max_w = rx - st_w - nx;
        let mut name: Vec<char> = r.name.chars().collect();
        let mut cut = false;
        while name.len() > 2 {
            let mut probe: String = name.iter().collect();
            if cut {
                probe.push('…');
            }
            if p.measure(&probe, unit(20.0), Font::Semi, 0) <= max_w {
                break;
            }
            name.pop();
            cut = true;
        }
        let mut shown: String = name.iter().collect();
        if cut {
            shown.push('…');
        }
        let colour = if r.down {
            p.theme.danger
        } else if r.me {
            sun
        } else if r.away {
            mist
        } else {
            sand
        };
        p.text(
            &shown,
            nx,
            cy - unit(20.0) * 0.62,
            TextStyle::new(unit(20.0), Font::Semi, colour).no_shadow(),
        );
        ry += row_h;
    }
    if more > 0 {
        let b = format!("AND {more} MORE");
        p.text(
            &b,
            x + pad,
            ry + unit(5.0),
            TextStyle::new(unit(15.0), Font::Semi, mist2).no_shadow().track(80),
        );
    }
}

#[derive(Clone, Debug, Default)]
pub struct JoinScreenView {
    pub phase: u8,
    pub server: String,
    pub player: String,
    pub headline: String,
    pub detail: String,
    pub progress: f32,
    pub resource_count: usize,
    pub log: Vec<String>,
}

pub fn join_screen(p: &mut Painter, v: &JoinScreenView) {
    let unit_scale = p.view.unit();
    let unit = |v: f32| (v * unit_scale).round();
    let view_w = p.view.width as f32;
    let view_h = p.view.height as f32;
    let (night0, night2, sand, mist, mist2, danger, flamingo, aqua) =
        (p.theme.night0, p.theme.night2, p.theme.sand, p.theme.mist, p.theme.mist2, p.theme.danger, p.theme.flamingo, p.theme.aqua);
    p.rect(0.0, 0.0, view_w, view_h, night0, 0.86);
    let w = unit(780.0).min(view_w - unit(48.0));
    let pad = unit(22.0);
    let band = unit(5.0);
    let head_h = unit(118.0);
    let refused = v.phase == 5;
    let inner = w - 2.0 * pad;
    let inset = unit(16.0);
    let font = if refused { unit(22.0) } else { unit(19.0) };
    let line_h = font + unit(5.0);
    let detail = if v.detail.is_empty() {
        if refused { "The server refused the connection.".to_string() } else { "Waiting…".to_string() }
    } else {
        v.detail.clone()
    };
    let lines = wrap(p.metrics, &detail, font, Font::Semi, inner - 2.0 * inset, 5);
    let status_h = unit(46.0) + line_h * lines.len() as f32;
    const LOG_LINES: usize = 7;
    let rows = if refused { LOG_LINES.min(v.log.len()) } else { LOG_LINES };
    let log_h = if rows > 0 { unit(52.0) + rows as f32 * unit(24.0) } else { 0.0 };
    let h = band + head_h + if refused { 0.0 } else { unit(98.0) } + status_h + log_h + pad;
    let x = ((view_w - w) / 2.0).round();
    let y = ((view_h - h) / 2.0).round();
    let accent = if refused { danger } else { flamingo };
    let detail_col = if refused { danger } else { aqua };
    p.rect(x, y, w, h, night0, 0.94);
    p.stripe(x, y, w, band, 1.0);
    let mut ty = y + band;
    let lw = logo_width(p, unit(20.0));
    logo(p, x + w - pad - lw, ty + unit(14.0), unit(20.0), mist2, true, 1.0);
    let mode = match v.phase {
        5 => "REFUSED",
        4.. => "SPAWN",
        2..=3 => "RESOURCES",
        1 => "QUEUE",
        _ => "NETWORK",
    };
    p.text(
        mode,
        x + pad,
        ty + unit(16.0),
        TextStyle::new(unit(14.0), Font::Bold, detail_col).no_shadow().track(120),
    );
    let title = if v.headline.is_empty() { "CONNECTING".to_string() } else { upper(&v.headline) };
    p.text(
        &title,
        x + pad,
        ty + unit(36.0),
        TextStyle::new(unit(34.0), Font::BlackIt, sand).no_shadow().track(18),
    );
    if !v.server.is_empty() {
        p.text(
            &v.server,
            x + pad,
            ty + unit(78.0),
            TextStyle::new(unit(18.0), Font::Semi, mist).no_shadow().track(20),
        );
    }
    if !v.player.is_empty() {
        let px = x + pad + p.measure(&v.server, unit(18.0), Font::Semi, 20) + unit(14.0);
        p.text(
            &v.player,
            px,
            ty + unit(78.0),
            TextStyle::new(unit(16.0), Font::Semi, mist2).no_shadow().track(20),
        );
    }
    ty += head_h;
    if !refused {
        p.rect(x + pad, ty, inner, 1.0, night2, 1.0);
        let progress = v.progress.clamp(0.0, 1.0);
        let pct = format!("{}%", (progress * 100.0).round() as i32);
        let count = v.resource_count.to_string();
        p.text(
            "PROGRESS",
            x + pad,
            ty + unit(14.0),
            TextStyle::new(unit(12.0), Font::Bold, mist2).no_shadow().track(80),
        );
        p.text(
            &pct,
            x + pad,
            ty + unit(30.0),
            TextStyle::new(unit(28.0), Font::Bold, sand).no_shadow().track(10),
        );
        let right = x + w - pad;
        p.text(
            "RESOURCES",
            right - p.measure("RESOURCES", unit(12.0), Font::Bold, 80),
            ty + unit(14.0),
            TextStyle::new(unit(12.0), Font::Bold, mist2).no_shadow().track(80),
        );
        p.text(
            &count,
            right - p.measure(&count, unit(28.0), Font::Bold, 10),
            ty + unit(30.0),
            TextStyle::new(unit(28.0), Font::Bold, sand).no_shadow().track(10),
        );
        let bar_y = ty + unit(74.0);
        p.rect(x + pad, bar_y, inner, unit(5.0), mist2, 0.45);
        p.rect(x + pad, bar_y, inner * progress.max(0.02), unit(5.0), accent, 1.0);
        let pulse = 0.55 + 0.45 * ((p.now % 1400) as f32 / 1400.0 * PI).sin().abs();
        p.dot(x + pad - unit(16.0), bar_y + unit(2.5), unit(8.0), accent, pulse);
        ty += unit(98.0);
    }
    p.rect(x + pad, ty, inner, status_h, detail_col, 0.08);
    p.rect(x + pad, ty, unit(4.0), status_h, detail_col, 1.0);
    p.text(
        if refused { "REASON" } else { "STATUS" },
        x + pad + inset,
        ty + unit(12.0),
        TextStyle::new(unit(13.0), Font::Bold, detail_col).no_shadow().track(100),
    );
    let mut dy = ty + unit(32.0);
    for line in &lines {
        p.text(
            line,
            x + pad + inset,
            dy,
            TextStyle::new(font, Font::Semi, sand).no_shadow().track(12),
        );
        dy += line_h;
    }
    if rows == 0 {
        return;
    }
    ty += status_h + unit(16.0);
    p.rect(x + pad, ty, inner, 1.0, night2, 1.0);
    ty += unit(12.0);
    p.text(
        "SESSION LOG",
        x + pad,
        ty,
        TextStyle::new(unit(12.0), Font::Bold, mist2).no_shadow().track(140),
    );
    ty += unit(22.0);
    let n = v.log.len();
    let start = n.saturating_sub(LOG_LINES);
    if n == 0 {
        p.text(
            "Waiting for the server…",
            x + pad,
            ty,
            TextStyle::new(unit(16.0), Font::Semi, mist2).no_shadow().track(12),
        );
    }
    for (offset, line) in v.log[start..].iter().enumerate() {
        let cur = start + offset + 1 == n;
        let text = short_join_path(line, 86);
        p.text(
            &text,
            x + pad,
            ty,
            TextStyle::new(unit(16.0), Font::Semi, if cur { sand } else { mist }).no_shadow().track(12),
        );
        ty += unit(24.0);
    }
}

#[derive(Clone, Debug)]
pub struct BadgeView {
    pub link: i32,
    pub server: String,
    pub name: String,
    pub reason: String,
    pub ping: i32,
    pub ver: String,
    pub ver_warn: bool,
}

impl Default for BadgeView {
    fn default() -> Self {
        BadgeView {
            link: 1,
            server: String::new(),
            name: String::new(),
            reason: String::new(),
            ping: 0,
            ver: String::new(),
            ver_warn: false,
        }
    }
}

pub fn badge(p: &mut Painter, v: &BadgeView, bottom_lift: f32) {
    let unit_scale = p.view.unit();
    let unit = |v: f32| (v * unit_scale).round();
    let view_w = p.view.width as f32;
    let view_h = p.view.height as f32;
    let h = unit(40.0);
    let x = unit(24.0);
    let y = view_h - unit(24.0) - h - bottom_lift;
    let size = unit(19.0);
    let lw = logo_width(p, unit(26.0));
    let logo_box = unit(11.0) + lw + unit(10.0) + lean(h);
    let (ok, warn, mist, danger, night0, sand) =
        (p.theme.ok, p.theme.warn, p.theme.mist, p.theme.danger, p.theme.night0, p.theme.sand);
    let c = match v.link {
        1 => ok,
        0 => warn,
        5 => mist,
        _ => danger,
    };
    let pulse = if v.link == 1 || v.link == 5 {
        1.0
    } else {
        0.5 + 0.5 * ((p.now % 1600) as f32 / 1600.0 * PI).sin().abs()
    };
    let mut main;
    let mut extra = String::new();
    let mut ping = String::new();
    match v.link {
        0 => main = format!("Connecting to {}", v.server),
        2 => main = format!("No answer from {}", v.server),
        3 => main = format!("Refused: {}", v.reason),
        4 => main = format!("Disconnected from {}", v.server),
        5 => {
            main = format!("Offline · {} servers", v.reason);
            extra = v.name.clone();
        }
        _ => {
            main = v.server.clone();
            extra = v.name.clone();
            ping = format!("{} ms", v.ping);
        }
    }
    let room = unit(760.0).min(view_w - 2.0 * x - unit(28.0));
    let mut said: Vec<String> = Vec::new();
    if v.link == 0 && !v.reason.is_empty() {
        said = wrap(p.metrics, &v.reason, unit(19.0), Font::Semi, room, 8);
    }
    if v.link == 3 && (v.reason.contains('\n') || p.measure(&main, size, Font::Semi, 20) > room) {
        main = format!("Refused by {}", v.server);
        said = wrap(p.metrics, &v.reason, unit(19.0), Font::Semi, room, 8);
    }
    if !said.is_empty() {
        let line_h = unit(27.0);
        let pad = unit(14.0);
        let mut wide = 0.0f32;
        for l in &said {
            wide = wide.max(p.measure(l, unit(19.0), Font::Semi, 20));
        }
        let tall = said.len() as f32 * line_h + unit(12.0);
        let top = y - unit(6.0) - tall;
        p.plate(x, top, wide + 2.0 * pad, tall, night0, 0.86);
        let mut ly = top + unit(6.0) + (line_h - unit(19.0) * 1.2) / 2.0;
        for l in &said {
            p.text(
                l,
                x + pad,
                ly,
                TextStyle::new(unit(19.0), Font::Semi, sand).no_shadow().track(20),
            );
            ly += line_h;
        }
    }
    let g = unit(14.0);
    let dot_d = unit(9.0);
    let w_main = p.measure(&main, size, Font::Semi, 20);
    let w_extra = if extra.is_empty() { 0.0 } else { p.measure(&extra, size, Font::Semi, 20) + g };
    let w_ping = if ping.is_empty() { 0.0 } else { p.measure(&ping, size, Font::Bold, 20) + g };
    let w_ver = if v.ver.is_empty() { 0.0 } else { p.measure(&v.ver, unit(15.0), Font::Semi, 20) + g };
    let dat_w = lean(h) + unit(12.0) + dot_d + g + w_main + w_extra + w_ping + w_ver + unit(16.0);
    p.rect(x + logo_box - lean(h), y, dat_w, h, night0, 0.86);
    p.plate(x, y, logo_box, h, sand, 1.0);
    logo(p, x + unit(11.0), y + (h - unit(26.0) * 1.2) / 2.0, unit(26.0), night0, true, 1.0);
    let mut tx = x + logo_box + unit(12.0);
    let ty = y + (h - size * 1.2) / 2.0;
    p.dot(tx + dot_d / 2.0, y + h / 2.0, dot_d, c, pulse);
    tx += dot_d + g;
    tx += p.text(
        &main,
        tx,
        ty,
        TextStyle::new(size, Font::Semi, sand).no_shadow().track(20),
    );
    if !extra.is_empty() {
        tx += g + p.text(
            &extra,
            tx + g,
            ty,
            TextStyle::new(size, Font::Semi, p.theme.mist).no_shadow().track(20),
        );
    }
    if !ping.is_empty() {
        tx += g + p.text(
            &ping,
            tx + g,
            ty,
            TextStyle::new(size, Font::Bold, Theme::ping_colour(p.theme, v.ping)).no_shadow().track(20),
        );
    }
    if !v.ver.is_empty() {
        p.text(
            &v.ver,
            tx + g,
            ty + unit(2.0),
            TextStyle::new(unit(15.0), Font::Semi, if v.ver_warn { warn } else { mist }).no_shadow().track(20),
        );
    }
}

#[derive(Clone, Debug, Default)]
pub struct LostView {
    pub server: String,
    pub left: i32,
    pub frac: f32,
    pub dropped: bool,
}

impl LostView {
    pub fn new(server: impl Into<String>, left: i32, frac: f32, dropped: bool) -> Self {
        LostView { server: server.into(), left, frac, dropped }
    }
}

pub fn lost_box(p: &mut Painter, v: &LostView) {
    let unit_scale = p.view.unit();
    let unit = |v: f32| (v * unit_scale).round();
    let view_w = p.view.width as f32;
    let view_h = p.view.height as f32;
    let (night0, danger, sand, mist2) = (p.theme.night0, p.theme.danger, p.theme.sand, p.theme.mist2);
    let title = if v.dropped { "DISCONNECTED" } else { "CONNECTION LOST" };
    let line = if v.dropped {
        format!("{} stopped answering. Join again from the launcher.", v.server)
    } else {
        format!("No answer from {}. Disconnecting in {} s unless it comes back.", v.server, v.left)
    };
    let t_size = unit(30.0);
    let l_size = unit(21.0);
    let pad = unit(26.0);
    let edge = unit(8.0);
    let wide = p.measure(title, t_size, Font::XBold, 40).max(p.measure(&line, l_size, Font::Semi, 15)) + 2.0 * pad + edge;
    let h = unit(132.0);
    let x = ((view_w - wide) / 2.0).round();
    let y = (view_h * 0.22).round();
    p.slant(x - lean(h) * 0.5, y, wide + lean(h), h, night0, 0.9);
    p.slant(x - lean(h) * 0.5, y, edge + lean(h), h, danger, 1.0);
    let tx = x + edge + pad;
    p.text(
        title,
        tx,
        y + unit(20.0),
        TextStyle::new(t_size, Font::XBold, sand).no_shadow().track(40),
    );
    p.text(
        &line,
        tx,
        y + unit(66.0),
        TextStyle::new(l_size, Font::Semi, sand).no_shadow().track(15),
    );
    if !v.dropped {
        let bw = wide - edge - 2.0 * pad - lean(h);
        let by = y + h - unit(22.0);
        p.rect(tx, by, bw, unit(5.0), mist2, 0.6);
        p.rect(tx, by, (bw * v.frac.clamp(0.0, 1.0)).round(), unit(5.0), danger, 1.0);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub strong: String,
    pub rest: String,
    pub colour: u32,
    pub born: u64,
}

pub fn notices(p: &mut Painter, list: &VecDeque<Notice>) {
    let unit_scale = p.view.unit();
    let unit = |v: f32| (v * unit_scale).round();
    let x = unit(24.0);
    let mut y = unit(40.0);
    let h = unit(38.0);
    let size = unit(21.0);
    let edge = unit(7.0);
    let (night0, sand) = (p.theme.night0, p.theme.sand);
    let newest = list.len().saturating_sub(1);
    for (idx, n) in list.iter().enumerate().rev() {
        let age = p.now.saturating_sub(n.born);
        let mut a = if age < 150 {
            age as f32 / 150.0
        } else if age > NOTICE_MS - NOTICE_FADE {
            (NOTICE_MS - age) as f32 / NOTICE_FADE as f32
        } else {
            1.0
        };
        if idx != newest {
            a *= 0.8;
        }
        let w_s = if n.strong.is_empty() {
            0.0
        } else {
            p.measure(&n.strong, size, Font::XBold, 15) + p.measure(" ", size, Font::Semi, 0)
        };
        let w_r = p.measure(&n.rest, size, Font::Semi, 15);
        let w = edge + unit(13.0) + w_s + w_r + unit(16.0) + lean(h);
        p.plate(x + edge * 0.5, y, w - edge * 0.5, h, night0, 0.84 * a);
        p.slant(x - lean(h) * 0.5, y, edge + lean(h), h, n.colour, a);
        let mut tx = x + edge + unit(13.0);
        let ty = y + (h - size * 1.2) / 2.0;
        if !n.strong.is_empty() {
            p.text(
                &n.strong,
                tx,
                ty,
                TextStyle::new(size, Font::XBold, sand).alpha(a).no_shadow().track(15),
            );
            tx += w_s;
        }
        p.text(
            &n.rest,
            tx,
            ty,
            TextStyle::new(size, Font::Semi, sand).alpha(a).no_shadow().track(15),
        );
        y += h + unit(6.0);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatKind {
    Player,
    System,
    Note,
    Me,
}

#[derive(Clone, Debug)]
pub struct ChatLine {
    pub name: String,
    pub body: String,
    pub colour: u32,
    pub born: u64,
    pub kind: ChatKind,
    pub stamp: String,
}

impl ChatLine {
    pub fn player(name: impl Into<String>, body: impl Into<String>, colour: u32, born: u64) -> Self {
        let name = name.into();
        let body = body.into();
        let mut kind = if name.is_empty() { ChatKind::System } else { ChatKind::Player };
        if !name.is_empty() {
            let b = body.as_bytes();
            if b.len() > 4
                && b[0] == b'/'
                && (b[1] == b'm' || b[1] == b'M')
                && (b[2] == b'e' || b[2] == b'E')
                && b[3] == b' '
                && body[4..].chars().any(|c| c != ' ')
            {
                kind = ChatKind::Me;
            }
        }
        ChatLine { name, body, colour, born, kind, stamp: String::new() }
    }

    pub fn note(tag: impl Into<String>, body: impl Into<String>, colour: u32, born: u64) -> Self {
        ChatLine { name: tag.into(), body: body.into(), colour, born, kind: ChatKind::Note, stamp: String::new() }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ChatHint {
    pub name: String,
    pub args: String,
    pub what: String,
    pub server: bool,
}

#[derive(Clone, Debug)]
pub struct ChatView {
    pub typing: bool,
    pub entry: String,
    pub cur: usize,
    pub sel_lo: usize,
    pub sel_hi: usize,
    pub max_chars: usize,
    pub last_edit: u64,
    pub lines: i32,
    pub lines_typing: i32,
    pub scroll: i32,
    pub pick: i32,
    pub hints: Vec<ChatHint>,
    pub hint_sel: usize,
    pub hint_usage: bool,
    pub flash: String,
    pub flash_at: u64,
    pub width: f32,
}

impl Default for ChatView {
    fn default() -> Self {
        ChatView {
            typing: false,
            entry: String::new(),
            cur: 0,
            sel_lo: 0,
            sel_hi: 0,
            max_chars: 150,
            last_edit: 0,
            lines: 7,
            lines_typing: 12,
            scroll: 0,
            pick: -1,
            hints: Vec::new(),
            hint_sel: 0,
            hint_usage: false,
            flash: String::new(),
            flash_at: 0,
            width: 660.0,
        }
    }
}

fn floor_char_boundary(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn me_body(body: &str) -> &str {
    let bytes = body.as_bytes();
    if bytes.len() <= 4 {
        return "";
    }
    let start = bytes[4..].iter().position(|&b| b != b' ').map(|p| p + 4).unwrap_or(body.len());
    let start = floor_char_boundary(body, start);
    &body[start..]
}

#[allow(clippy::too_many_arguments)]
pub fn chat_box(p: &mut Painter, lines: &VecDeque<ChatLine>, v: &ChatView, bottom_lift: f32, entry_from: &mut usize) {
    let unit_scale = p.view.unit();
    let unit = |v: f32| (v * unit_scale).round();
    let view_h = p.view.height as f32;
    let x = unit(24.0);
    let w = unit(v.width);
    let size = unit(21.0);
    let body = (size * 0.86).round();
    let row_h = unit(27.0);
    let mut bottom = view_h - unit(24.0) - unit(40.0) - unit(20.0) - bottom_lift;
    let cmd = v.entry.starts_with('/');
    let (night0, night2, sand, mist, mist2, aqua, flamingo, ok, warn, sun, pink) =
        (p.theme.night0, p.theme.night2, p.theme.sand, p.theme.mist, p.theme.mist2, p.theme.aqua, p.theme.flamingo, p.theme.ok, p.theme.warn, p.theme.sun, p.theme.flamingo);
    if v.typing {
        let h = unit(42.0);
        let y = bottom - h;
        p.plate(x, y, w, h, night0, 0.9);
        p.stripe(x, y + h, w * 0.42, unit(3.0), 1.0);
        let chip_text = if cmd { "CMD" } else { "SAY" };
        let chip_col = if cmd { aqua } else { flamingo };
        let chip_w = p.measure(chip_text, unit(15.0), Font::XBold, 100) + unit(22.0) + lean(h - unit(12.0));
        p.slant(x + unit(8.0), y + unit(6.0), chip_w, h - unit(12.0), chip_col, 1.0);
        p.text(
            chip_text,
            x + unit(8.0) + chip_w / 2.0,
            y + (h - unit(15.0) * 1.2) / 2.0 + unit(1.0),
            TextStyle::new(unit(15.0), Font::XBold, night0).align(Align::Center).no_shadow().track(100),
        );
        let tx = x + unit(8.0) + chip_w + unit(12.0);
        let mut right = x + w - lean(h) - unit(10.0);
        let metrics = p.metrics;
        let n = v.entry.chars().count();
        let flashing = !v.flash.is_empty() && p.now.saturating_sub(v.flash_at) < 1400;
        if flashing {
            right -= p.text(
                &v.flash,
                right,
                y + (h - unit(14.0) * 1.2) / 2.0 + unit(1.0),
                TextStyle::new(unit(14.0), Font::XBold, ok).align(Align::Right).no_shadow().track(100),
            ) + unit(12.0);
        } else if v.entry.is_empty() {
            p.text(
                "/HELP COMMANDS · ESC CLOSE",
                right,
                y + (h - unit(14.0) * 1.2) / 2.0 + unit(1.0),
                TextStyle::new(unit(14.0), Font::Semi, mist2).align(Align::Right).no_shadow().track(100),
            );
        } else {
            let b = format!("{n}/{}", v.max_chars);
            let cw = p.plain_measure(&b, unit(15.0).round());
            p.plain(
                &b,
                right - cw,
                y + (h - unit(15.0) * 1.25) / 2.0,
                unit(15.0).round(),
                if n + 10 >= v.max_chars { warn } else { mist2 },
                1.0,
            );
            right -= cw + unit(12.0);
        }
        let room = (right - tx - unit(12.0)).max(unit(60.0));
        let e = &v.entry;
        if *entry_from > e.len() || p.plain_measure(e, body) <= room {
            *entry_from = 0;
        }
        let cur = floor_char_boundary(e, v.cur);
        if cur < *entry_from {
            *entry_from = cur;
        }
        *entry_from = floor_char_boundary(e, *entry_from);
        while *entry_from < cur && p.plain_measure(&e[*entry_from..cur], body) > room {
            *entry_from += 1;
            while *entry_from < e.len() && (e.as_bytes()[*entry_from] & 0xC0) == 0x80 {
                *entry_from += 1;
            }
        }
        let from = *entry_from;
        let to = fit_to(p.metrics, e, from, room, body);
        let ty = y + (h - body * 1.25) / 2.0;
        let at = |i: usize| -> f32 {
            let i = floor_char_boundary(e, i.clamp(from, to));
            tx + crate::metrics::plain_measure(metrics, &e[from..i], body)
        };
        if v.sel_hi > v.sel_lo && v.sel_hi > from && v.sel_lo < to {
            let a0 = at(v.sel_lo);
            let a1 = at(v.sel_hi);
            p.rect(a0, y + unit(8.0), a1 - a0, h - unit(16.0), aqua, 0.42);
        }
        let shown = &e[from..to];
        p.plain(shown, tx, ty, body, sand, 1.0);
        if from > 0 {
            p.rect(tx - unit(7.0), y + unit(12.0), unit(2.0), h - unit(24.0), mist2, 1.0);
        }
        if to < e.len() {
            p.rect(tx + room + unit(5.0), y + unit(12.0), unit(2.0), h - unit(24.0), mist2, 1.0);
        }
        let lit = p.now.saturating_sub(v.last_edit) < 600 || (p.now / 530).is_multiple_of(2);
        if lit {
            p.rect(at(cur).round(), y + unit(9.0), unit(2.0), h - unit(18.0), if cmd { aqua } else { flamingo }, 1.0);
        }
        bottom = y - unit(10.0);
        if !v.hints.is_empty() {
            let hh = unit(30.0);
            let pad = unit(12.0);
            let most = v.hints.len().min(6);
            let mut col_w = 0.0f32;
            for hn in v.hints.iter().take(most) {
                col_w = col_w.max(p.measure(&format!("/{}", hn.name), unit(19.0), Font::XBold, 15));
            }
            let panel_w = w * 0.86;
            let panel_h = most as f32 * hh + unit(10.0) + if v.hints.len() > most { hh * 0.8 } else { 0.0 };
            let py = bottom - panel_h;
            p.rect(x, py, panel_w, panel_h, night0, 0.88);
            p.rect(x, py, unit(3.0), panel_h, aqua, 1.0);
            let mut ry = py + unit(5.0);
            for (i, hn) in v.hints.iter().take(most).enumerate() {
                let sel = !v.hint_usage && i == v.hint_sel;
                if sel {
                    p.rect(x + unit(3.0), ry, panel_w - unit(3.0), hh, night2, 1.0);
                    p.rect(x, ry, unit(3.0), hh, flamingo, 1.0);
                }
                let mut hx = x + pad;
                let hy = ry + (hh - unit(19.0) * 1.2) / 2.0;
                let name = format!("/{}", hn.name);
                p.text(
                    &name,
                    hx,
                    hy,
                    TextStyle::new(unit(19.0), Font::XBold, if hn.server { p.theme.sunset } else { aqua }).no_shadow().track(15),
                );
                hx += col_w + unit(12.0);
                if !hn.args.is_empty() {
                    hx += p.text(
                        &hn.args,
                        hx,
                        hy + unit(1.0),
                        TextStyle::new(unit(17.0), Font::Semi, sand).no_shadow().track(15),
                    ) + unit(12.0);
                }
                p.text(
                    &hn.what,
                    hx,
                    hy + unit(1.0),
                    TextStyle::new(unit(17.0), Font::Semi, mist).no_shadow().track(15),
                );
                if hn.server {
                    p.text(
                        "SERVER",
                        x + panel_w - pad,
                        hy + unit(3.0),
                        TextStyle::new(unit(13.0), Font::Bold, mist2).align(Align::Right).no_shadow().track(100),
                    );
                }
                ry += hh;
            }
            if v.hints.len() > most {
                let b = format!("+{} MORE · TAB", v.hints.len() - most);
                p.text(
                    &b,
                    x + pad,
                    ry + unit(2.0),
                    TextStyle::new(unit(14.0), Font::Semi, mist2).no_shadow().track(100),
                );
            }
            bottom = py - unit(8.0);
        }
    }
    let max_w = w - unit(20.0);
    let indent = unit(14.0);
    let most = if v.typing { v.lines_typing } else { v.lines };
    let skip = if v.typing { v.scroll.max(0) } else { 0 };
    let mut shown = 0i32;
    let mut index = 0i32;
    let mut y = bottom;
    if v.typing && skip > 0 {
        let b = format!("{skip} NEWER BELOW · PGDN");
        let bw = p.measure(&b, unit(14.0), Font::Bold, 100) + unit(24.0);
        y -= unit(24.0);
        p.slant(x, y, bw, unit(22.0), sun, 1.0);
        p.text(
            &b,
            x + bw / 2.0,
            y + (unit(22.0) - unit(14.0) * 1.2) / 2.0 + unit(1.0),
            TextStyle::new(unit(14.0), Font::Bold, night0).align(Align::Center).no_shadow().track(100),
        );
        y -= unit(6.0);
    }
    for line in lines.iter().rev() {
        if shown >= most {
            break;
        }
        if index < skip {
            index += 1;
            continue;
        }
        let age = p.now.saturating_sub(line.born);
        if !v.typing && age > CHAT_MS {
            break;
        }
        let a = if v.typing || age < CHAT_MS - 1000 {
            1.0
        } else {
            (CHAT_MS - age) as f32 / 1000.0
        };
        let stamp_w = if v.typing { p.plain_measure("00:00", unit(15.0).round()) + unit(10.0) } else { 0.0 };
        let mut head = line.name.clone();
        let head_w = match line.kind {
            ChatKind::Player => p.measure(&head, size, Font::XBold, 15) + unit(8.0),
            ChatKind::Me => {
                head = format!("* {}", line.name);
                p.measure(&head, size, Font::XBold, 15) + unit(8.0)
            }
            ChatKind::Note => {
                head = upper(&head);
                p.measure(&head, unit(14.0), Font::XBold, 100) + unit(16.0) + lean(unit(18.0)) + unit(8.0)
            }
            ChatKind::System => 0.0,
        };
        let said = if line.kind == ChatKind::Me { me_body(&line.body) } else { line.body.as_str() };
        let mut rows = plain_wrap(
            p.metrics,
            said,
            body,
            (max_w - stamp_w - head_w - unit(16.0)).max(unit(80.0)),
            max_w - indent - unit(16.0),
        );
        if rows.is_empty() {
            rows.push(String::new());
        }
        let picked = v.typing && v.pick == index;
        for r in (0..rows.len()).rev() {
            y -= row_h;
            let first = r == 0;
            let lead = if first { stamp_w + head_w } else { indent };
            let rw = lead + p.plain_measure(&rows[r], body) + unit(26.0);
            let edge = if line.kind == ChatKind::System { mist2 } else { line.colour };
            p.rect(
                x,
                y,
                if picked { w } else { rw.min(w) },
                row_h - unit(2.0),
                if picked { night2 } else { night0 },
                if picked { 0.95 } else { 0.58 } * a,
            );
            p.rect(
                x,
                y,
                unit(if picked { 4.0 } else { 3.0 }),
                row_h - unit(2.0),
                if picked { pink } else { edge },
                a,
            );
            let mut tx = x + unit(12.0);
            let ty = y + (row_h - unit(2.0) - size * 1.2) / 2.0;
            if first {
                if v.typing {
                    p.plain(&line.stamp, tx, ty + unit(4.0), unit(15.0).round(), mist2, a);
                    tx += stamp_w;
                }
                match line.kind {
                    ChatKind::Player | ChatKind::Me => {
                        p.text(
                            &head,
                            tx,
                            ty,
                            TextStyle::new(size, Font::XBold, line.colour).alpha(a).track(15),
                        );
                        tx += head_w;
                    }
                    ChatKind::Note => {
                        let cw = head_w - unit(8.0);
                        let ch = unit(18.0);
                        p.slant(tx, y + (row_h - unit(2.0) - ch) / 2.0, cw, ch, line.colour, a);
                        p.text(
                            &head,
                            tx + cw / 2.0,
                            y + (row_h - unit(2.0) - unit(14.0) * 1.2) / 2.0 + unit(1.0),
                            TextStyle::new(unit(14.0), Font::XBold, night0).alpha(a).align(Align::Center).no_shadow().track(100),
                        );
                        tx += head_w;
                    }
                    ChatKind::System => {}
                }
            } else {
                tx = x + unit(12.0) + indent;
            }
            let ink = match line.kind {
                ChatKind::System => mist,
                ChatKind::Me => sun,
                _ => sand,
            };
            p.plain(&rows[r], tx, ty + unit(1.0), body, ink, a);
            if picked && first {
                p.text(
                    "CTRL+C COPY",
                    x + w - unit(10.0),
                    ty + unit(4.0),
                    TextStyle::new(unit(13.0), Font::Bold, flamingo).align(Align::Right).no_shadow().track(100),
                );
            }
        }
        y -= unit(2.0);
        shown += 1;
        index += 1;
    }
    if v.typing && index < lines.len() as i32 && shown >= most {
        p.text(
            "PGUP OLDER",
            x + unit(4.0),
            y - unit(20.0),
            TextStyle::new(unit(13.0), Font::Bold, mist2).no_shadow().track(100),
        );
    }
}

pub fn fps_badge(p: &mut Painter, fps: i32) {
    let unit_scale = p.view.unit();
    let unit = |v: f32| (v * unit_scale).round();
    let view_w = p.view.width as f32;
    let (night0, sand, mist, ok, warn, danger) = (p.theme.night0, p.theme.sand, p.theme.mist, p.theme.ok, p.theme.warn, p.theme.danger);
    let b = fps.to_string();
    let h = unit(30.0);
    let size = unit(19.0).round();
    let nw = p.plain_measure(&b, size);
    let lw = p.measure("FPS", unit(13.0), Font::XBold, 100);
    let w = nw + lw + unit(34.0) + lean(h);
    let x = ((view_w - w) / 2.0).round();
    let y = unit(14.0);
    p.plate(x, y, w, h, night0, 0.85);
    p.rect(x, y, unit(3.0), h, if fps >= 50 { ok } else if fps >= 30 { warn } else { danger }, 1.0);
    p.plain(&b, x + unit(14.0), y + (h - size * 1.25) / 2.0, size, sand, 1.0);
    p.text(
        "FPS",
        x + unit(14.0) + nw + unit(8.0),
        y + (h - unit(13.0) * 1.2) / 2.0 + unit(1.0),
        TextStyle::new(unit(13.0), Font::XBold, mist).no_shadow().track(100),
    );
}

#[allow(clippy::too_many_arguments)]
pub fn meter_bar(p: &mut Painter, x: f32, y: f32, w: f32, h: f32, level: f32, mark: f32, a: f32) {
    let unit_scale = p.view.unit();
    let unit = |v: f32| (v * unit_scale).round();
    let n = ((w / unit(9.0).max(1.0)) as i32).max(6);
    let gap = unit(2.0).max(1.0);
    let sw = (w - gap * (n - 1) as f32) / n as f32;
    let lit = (level.clamp(0.0, 1.0) * n as f32).round() as i32;
    let (ok, warn, danger, sand) = (p.theme.ok, p.theme.warn, p.theme.danger, p.theme.sand);
    for i in 0..n {
        let f = i as f32 / n as f32;
        let c = if f < 0.65 { ok } else if f < 0.85 { warn } else { danger };
        let sx = x + i as f32 * (sw + gap);
        if i < lit {
            p.rect(sx, y, sw, h, c, a);
        } else {
            p.rect(sx, y, sw, h, 0xFFFFFF, 0.14 * a);
        }
    }
    if mark >= 0.0 {
        p.rect((x + w * mark.clamp(0.0, 1.0)).round() - unit(1.0), y - unit(4.0), unit(2.0), h + unit(8.0), sand, a);
    }
}

pub fn mic_meter(rms: f32) -> f32 {
    if rms <= 0.0 {
        return 0.0;
    }
    ((20.0 * rms.log10() + 54.0) / 48.0).clamp(0.0, 1.0)
}

pub fn mic_icon(p: &mut Painter, cx: f32, cy: f32, s: f32, rgb: u32, a: f32) {
    let bw = (s * 0.36).round();
    let bh = (s * 0.56).round();
    let t = (s * 0.09).round().max(1.0);
    let top = (cy - s / 2.0).round();
    p.rect((cx - bw / 2.0).round(), top, bw, bh, rgb, a);
    let cw = (s * 0.62).round();
    let cl = (cx - cw / 2.0).round();
    let c_top = top + (bh * 0.55).round();
    let c_bot = top + (s * 0.74).round();
    p.rect(cl, c_top, t, c_bot - c_top, rgb, a);
    p.rect(cl + cw - t, c_top, t, c_bot - c_top, rgb, a);
    p.rect(cl, c_bot - t, cw, t, rgb, a);
    p.rect((cx - t / 2.0).round(), c_bot, t, (s * 0.16).round(), rgb, a);
    p.rect((cx - bw / 2.0).round(), top + (s * 0.9).round(), bw, t, rgb, a);
}

#[derive(Clone, Debug)]
pub struct VoiceView {
    pub mic: i32,
    pub talking: bool,
    pub level: f32,
    pub idle: String,
    pub status: String,
    pub status_colour: u32,
    pub warn: String,
    pub talkers: Vec<String>,
}

impl Default for VoiceView {
    fn default() -> Self {
        VoiceView {
            mic: 1,
            talking: false,
            level: 0.0,
            idle: String::new(),
            status: String::new(),
            status_colour: 0,
            warn: String::new(),
            talkers: Vec::new(),
        }
    }
}

pub fn speaker_icon(p: &mut Painter, cx: f32, cy: f32, s: f32, rgb: u32, a: f32, waves: f32) {
    let box_w = (s * 0.2).round();
    let box_h = (s * 0.34).round();
    let left = (cx - s * 0.42).round();
    p.rect(left, (cy - box_h / 2.0).round(), box_w, box_h, rgb, a);
    let steps = 5;
    let step_w = (s * 0.07).round().max(1.0);
    for i in 0..steps {
        let h = (box_h + (s * 0.86 - box_h) * (i + 1) as f32 / steps as f32).round();
        p.rect(left + box_w + i as f32 * step_w, (cy - h / 2.0).round(), step_w, h, rgb, a);
    }
    let wx = left + box_w + steps as f32 * step_w + (s * 0.1).round();
    let bw = (s * 0.08).round().max(2.0);
    let gap = (s * 0.07).round().max(2.0);
    for i in 0..3 {
        let base = s * (0.22 + 0.16 * i as f32);
        let h = (if waves > 0.0 { base * (0.45 + 0.75 * waves.min(1.0)) } else { base }).round();
        p.rect(
            wx + i as f32 * (bw + gap),
            (cy - h / 2.0).round(),
            bw,
            h,
            rgb,
            if waves > 0.0 { a } else { a * 0.35 },
        );
    }
}

pub fn voice_corner(p: &mut Painter, v: &VoiceView) {
    let unit_scale = p.view.unit();
    let unit = |v: f32| (v * unit_scale).round();
    let view_w = p.view.width as f32;
    let view_h = p.view.height as f32;
    let (night0, aqua, mist, sand, danger, warn) = (p.theme.night0, p.theme.aqua, p.theme.mist, p.theme.sand, p.theme.danger, p.theme.warn);
    let s = unit(44.0);
    let x = view_w - unit(16.0) - s;
    let y = view_h - unit(16.0) - s;
    let problem = v.mic < 0;
    let edge_c = if problem {
        danger
    } else if v.talking {
        if v.status.is_empty() { aqua } else { v.status_colour }
    } else {
        mist
    };
    p.rect(x, y, s, s, night0, if v.talking || problem { 0.86 } else { 0.55 });
    p.rect(x, y, unit(4.0), s, edge_c, if v.talking || problem { 1.0 } else { 0.6 });
    let level = if v.talking { mic_meter(v.level).max(0.15) } else { 0.0 };
    speaker_icon(
        p,
        x + s / 2.0 + unit(2.0),
        y + s / 2.0,
        unit(26.0),
        if problem { danger } else if v.talking { sand } else { mist },
        if v.talking || problem { 1.0 } else { 0.75 },
        level,
    );
    let mut right = x - unit(8.0);
    let rh = unit(26.0);
    let ry = view_h - unit(16.0) - rh;
    let size = unit(16.0);
    let n = v.talkers.len().min(4);
    let extra = if v.talkers.len() > n { 1 } else { 0 };
    for i in 0..n + extra {
        let name = if i < n { v.talkers[i].clone() } else { format!("+{}", v.talkers.len() - n) };
        let wn = p.measure(&name, size, Font::Bold, 15);
        let rw = unit(5.0) + unit(8.0) + unit(14.0) + unit(6.0) + wn + unit(10.0);
        let rx = right - rw;
        p.rect(rx, ry, rw, rh, night0, 0.78);
        p.rect(rx, ry, unit(4.0), rh, aqua, 1.0);
        voice_bars(p, rx + unit(13.0), ry + rh / 2.0, unit(13.0), aqua, 1.0, (i * 7 + name.len()) as u32);
        p.text(
            &name,
            rx + unit(33.0),
            ry + (rh - size * 1.2) / 2.0,
            TextStyle::new(size, Font::Bold, sand).no_shadow().track(15),
        );
        right = rx - unit(6.0);
    }
    let warn_text = if problem { "NO MICROPHONE".to_string() } else { v.warn.clone() };
    if !warn_text.is_empty() {
        let ww = p.measure(&warn_text, unit(14.0), Font::Bold, 100) + unit(16.0);
        p.rect(right - ww, ry, ww, rh, night0, 0.78);
        p.text(
            &warn_text,
            right - ww + unit(8.0),
            ry + (rh - unit(14.0) * 1.2) / 2.0,
            TextStyle::new(unit(14.0), Font::Bold, if problem { danger } else { warn }).no_shadow().track(100),
        );
    }
}


