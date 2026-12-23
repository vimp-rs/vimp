use crate::draw::{lean, Painter};
use crate::palette::{Align, Font, TextStyle};
use crate::text::{plain_wrap, upper};
use crate::widgets::{logo, logo_width, meter_bar};

#[derive(Clone, Debug, PartialEq)]
pub struct MenuRow {
    pub group: String,
    pub label: String,
    pub value: String,
    pub hint: String,
    pub toggle: i32,
    pub level: f32,
    pub meter: f32,
    pub mark: f32,
    pub button: bool,
    pub plain: bool,
}

impl Default for MenuRow {
    fn default() -> Self {
        MenuRow {
            group: String::new(),
            label: String::new(),
            value: String::new(),
            hint: String::new(),
            toggle: -1,
            level: -1.0,
            meter: -1.0,
            mark: -1.0,
            button: false,
            plain: false,
        }
    }
}

impl MenuRow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_group(mut self, group: &str) -> Self {
        self.group = group.to_string();
        self
    }

    pub fn with_label(mut self, label: &str) -> Self {
        self.label = label.to_string();
        self
    }

    pub fn with_value(mut self, value: &str) -> Self {
        self.value = value.to_string();
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MenuView {
    pub title: String,
    pub key_name: String,
    pub status: String,
    pub pages: String,
    pub rows: Vec<MenuRow>,
    pub sel: i32,
}

impl Default for MenuView {
    fn default() -> Self {
        MenuView {
            title: "SETTINGS".to_string(),
            key_name: String::new(),
            status: String::new(),
            pages: String::new(),
            rows: Vec::new(),
            sel: 0,
        }
    }
}

pub fn menu(p: &mut Painter, v: &MenuView) {
    let view = p.view;
    let u = |value: f32| view.u(value);
    let width = view.width as f32;
    let height = view.height as f32;
    let theme = p.theme.clone();
    p.rect(0.0, 0.0, width, height, 0x000000, 0.35);
    let w = u(620.0);
    let pad = u(22.0);
    let row_h = u(42.0);
    let group_h = u(36.0);
    let band = u(5.0);
    let head_h = u(62.0);
    let foot_h = u(54.0);
    let n = v.rows.len();
    let room = height - u(60.0) - (band + head_h + foot_h + u(6.0));
    let span = |a: usize, b: usize| -> f32 {
        let mut t = 0.0;
        for i in a..b {
            t += row_h;
            if i == a || v.rows[i].group != v.rows[i - 1].group {
                t += group_h;
            }
        }
        t
    };
    let mut first = 0usize;
    let mut end = n;
    if span(0, n) > room {
        let sel = v.sel.clamp(0, n.saturating_sub(1) as i32) as usize;
        first = sel;
        end = sel + 1;
        loop {
            let mut grew = false;
            if first > 0 && span(first - 1, end) <= room {
                first -= 1;
                grew = true;
            }
            if end < n && span(first, end + 1) <= room {
                end += 1;
                grew = true;
            }
            if !grew {
                break;
            }
        }
    }
    let h = band + head_h + foot_h + u(6.0) + span(first, end);
    let x = ((width - w) / 2.0).round();
    let y = ((height - h) / 2.0).round();
    p.rect(x, y, w, h, theme.night0, 0.92);
    p.stripe(x, y, w, band, 1.0);
    let ty = y + band;
    p.text(
        &v.title,
        x + pad,
        ty + u(12.0),
        TextStyle::new(u(34.0), Font::BlackIt, theme.sand).no_shadow(),
    );
    let mut right = x + w - pad;
    if !v.key_name.is_empty() {
        let kw = p.measure(&v.key_name, u(15.0), Font::Bold, 60) + u(10.0);
        p.rect(right - kw, ty + u(22.0), kw, u(19.0), theme.mist, 1.0);
        p.text(
            &v.key_name,
            right - kw / 2.0,
            ty + u(22.0),
            TextStyle::new(u(15.0), Font::Bold, theme.night0)
                .align(Align::Center)
                .no_shadow()
                .track(60),
        );
        right -= kw + u(8.0);
    }
    let lw = logo_width(p, u(20.0));
    logo(p, right - lw, ty + u(20.0), u(20.0), theme.mist2, true, 1.0);
    let mut ry = ty + head_h;
    let mut last = String::new();
    if first > 0 {
        p.text(
            "\u{2191} MORE",
            x + w / 2.0,
            ty + head_h - u(18.0),
            TextStyle::new(u(14.0), Font::Bold, theme.mist).align(Align::Center).no_shadow(),
        );
    }
    for (i, r) in v.rows.iter().enumerate().take(end).skip(first) {
        if i == first || r.group != last {
            last = r.group.clone();
            if r.plain {
                let lines = plain_wrap(p.metrics, &r.group, u(15.0), u(460.0), u(460.0));
                if let Some(line) = lines.first() {
                    p.plain(line, x + pad, ry + u(12.0), u(15.0), theme.mist, 1.0);
                }
            } else {
                p.text(
                    &upper(&r.group),
                    x + pad,
                    ry + u(12.0),
                    TextStyle::new(u(15.0), Font::Bold, theme.mist).no_shadow().track(140),
                );
            }
            p.rect(x + pad, ry + group_h - u(5.0), w - 2.0 * pad, u(1.0), theme.mist2, 0.5);
            ry += group_h;
        }
        let on = i as i32 == v.sel;
        let cy = ry + row_h / 2.0;
        if on {
            p.plate(x + u(8.0), ry + u(2.0), w - u(16.0), row_h - u(4.0), 0xFFFFFF, 0.08);
            let l = lean(row_h - u(4.0));
            p.slant(
                x + u(8.0) - l * 0.5,
                ry + u(2.0),
                u(6.0) + l,
                row_h - u(4.0),
                theme.flamingo,
                1.0,
            );
        }
        if r.plain {
            let lines = plain_wrap(p.metrics, &r.label, u(21.0), u(360.0), u(360.0));
            if let Some(line) = lines.first() {
                let rgb = if on { theme.sand } else { 0xD9D2E9 };
                p.plain(line, x + pad + u(8.0), cy - u(21.0) * 0.62, u(21.0), rgb, 1.0);
            }
        } else {
            let rgb = if on { theme.sand } else { 0xD9D2E9 };
            p.text(
                &r.label,
                x + pad + u(8.0),
                cy - u(21.0) * 0.62,
                TextStyle::new(u(21.0), Font::Semi, rgb).no_shadow(),
            );
        }
        let mut vx = x + w - pad - u(8.0);
        if r.meter >= 0.0 {
            meter_bar(p, vx - u(240.0), cy - u(7.0), u(240.0), u(14.0), r.meter, r.mark, 1.0);
        } else if r.button {
            let bw = p.measure(&r.value, u(16.0), Font::Bold, 80) + u(28.0);
            if on {
                p.slant(vx - bw, cy - u(14.0), bw, u(28.0), theme.flamingo, 1.0);
            } else {
                p.slant(vx - bw, cy - u(14.0), bw, u(28.0), theme.mist2, 0.7);
            }
            p.text(
                &upper(&r.value),
                vx - bw / 2.0,
                cy - u(16.0) * 0.62,
                TextStyle::new(u(16.0), Font::Bold, theme.sand)
                    .align(Align::Center)
                    .no_shadow()
                    .track(80),
            );
        } else if r.toggle >= 0 {
            let tw = u(44.0);
            let th = u(20.0);
            let tx0 = vx - tw;
            let on_toggle = r.toggle != 0;
            if on_toggle {
                p.rect(tx0, cy - th / 2.0, tw, th, theme.ok, 0.9);
            } else {
                p.rect(tx0, cy - th / 2.0, tw, th, theme.mist2, 0.6);
            }
            let kn = th - u(6.0);
            let kx = if on_toggle { tx0 + tw - u(3.0) - kn } else { tx0 + u(3.0) };
            let kc = if on_toggle { theme.night0 } else { theme.sand };
            p.rect(kx, cy - kn / 2.0, kn, kn, kc, 1.0);
            p.text(
                if on_toggle { "ON" } else { "OFF" },
                tx0 - u(10.0),
                cy - u(15.0) * 0.62,
                TextStyle::new(u(15.0), Font::Bold, if on_toggle { theme.ok } else { theme.mist })
                    .align(Align::Right)
                    .no_shadow()
                    .track(100),
            );
        } else {
            let vw = p.measure(&r.value, u(20.0), Font::Bold, 20);
            if on {
                p.text(
                    ">",
                    vx,
                    cy - u(22.0) * 0.66,
                    TextStyle::new(u(22.0), Font::Bold, theme.flamingo)
                        .align(Align::Right)
                        .no_shadow(),
                );
                vx -= u(18.0);
            }
            let vy = cy - u(20.0) * 0.62 - if r.level >= 0.0 { u(4.0) } else { 0.0 };
            p.text(
                &r.value,
                vx,
                vy,
                TextStyle::new(u(20.0), Font::Bold, if on { theme.sun } else { theme.sand })
                    .align(Align::Right)
                    .no_shadow()
                    .track(20),
            );
            if r.level >= 0.0 {
                let bw = vw.max(u(90.0));
                p.rect(vx - bw, cy + u(10.0), bw, u(3.0), 0xFFFFFF, 0.18);
                p.rect(
                    vx - bw,
                    cy + u(10.0),
                    (bw * r.level.clamp(0.0, 1.0)).round(),
                    u(3.0),
                    if on { theme.sun } else { theme.mist },
                    1.0,
                );
            }
            if on {
                let left = vx - vw.max(if r.level >= 0.0 { u(90.0) } else { 0.0 }) - u(8.0);
                p.text(
                    "<",
                    left,
                    cy - u(22.0) * 0.66,
                    TextStyle::new(u(22.0), Font::Bold, theme.flamingo)
                        .align(Align::Right)
                        .no_shadow(),
                );
            }
        }
        ry += row_h;
    }
    let fy = ry + u(8.0);
    if end < n {
        p.text(
            "\u{2193} MORE",
            x + w / 2.0,
            ry - u(15.0),
            TextStyle::new(u(14.0), Font::Bold, theme.mist).align(Align::Center).no_shadow(),
        );
    }
    p.rect(x, fy - u(2.0), w, u(1.0), theme.mist2, 0.5);
    if v.sel >= 0 && (v.sel as usize) < v.rows.len() && !v.rows[v.sel as usize].hint.is_empty() {
        p.text(
            &v.rows[v.sel as usize].hint,
            x + pad,
            fy + u(6.0),
            TextStyle::new(u(17.0), Font::Semi, theme.mist).no_shadow(),
        );
    }
    let footer = if v.pages.is_empty() {
        "\u{2191}\u{2193} CHOOSE \u{00b7} \u{2190}\u{2192} CHANGE \u{00b7} ESC CLOSE".to_string()
    } else {
        format!(
            "\u{2191}\u{2193} CHOOSE \u{00b7} \u{2190}\u{2192} CHANGE \u{00b7} ESC CLOSE \u{00b7} {}",
            v.pages
        )
    };
    p.text(
        &footer,
        x + pad,
        fy + u(30.0),
        TextStyle::new(u(14.0), Font::Semi, theme.mist2).no_shadow().track(100),
    );
    if !v.status.is_empty() {
        p.text(
            &upper(&v.status),
            x + w - pad,
            fy + u(30.0),
            TextStyle::new(u(14.0), Font::Bold, theme.ok)
                .align(Align::Right)
                .no_shadow()
                .track(100),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::DrawList;
    use crate::metrics::ApproxMetrics;
    use crate::palette::Theme;
    use crate::draw::Viewport;

    fn render(view: &MenuView) -> DrawList {
        let mut list = DrawList::new(Viewport::new(1920, 1080, 1.0));
        let theme = Theme::default();
        let mut p = Painter::new(&mut list, &theme, 0, &ApproxMetrics);
        menu(&mut p, view);
        list
    }

    fn texts(list: &DrawList) -> Vec<&str> {
        list.texts()
            .filter_map(|op| match op {
                crate::draw::DrawOp::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    fn view(rows: Vec<MenuRow>) -> MenuView {
        MenuView {
            title: "SETTINGS".into(),
            key_name: "F2".into(),
            pages: "TAB DEBUG \u{00b7} TESTS".into(),
            rows,
            sel: 0,
            status: String::new(),
        }
    }

    #[test]
    fn menu_draws_title_key_badge_row_values_hint_footer_and_status() {
        let mut row = MenuRow::new();
        row.group = "Interface".into();
        row.label = "Name tag distance".into();
        row.value = "150 m".into();
        row.hint = "Players further away get no tag.".into();
        row.level = 0.4;
        let mut v = view(vec![row]);
        v.status = "Saved".into();
        let list = render(&v);
        let t = texts(&list);
        for expected in [
            "SETTINGS",
            "F2",
            "INTERFACE",
            "Name tag distance",
            "150 m",
            ">",
            "<",
            "Players further away get no tag.",
            "SAVED",
        ] {
            assert!(t.contains(&expected), "missing {expected:?} in {t:?}");
        }
        assert!(t.iter().any(|s| s.contains("\u{2191}\u{2193} CHOOSE")));
        assert!(t.iter().any(|s| s.contains("TAB DEBUG \u{00b7} TESTS")));
        assert!(list.rects().count() > 5);
    }

    #[test]
    fn toggle_button_meter_plain_and_more_markers_render() {
        let mut toggle = MenuRow::new();
        toggle.group = "Interface".into();
        toggle.label = "Debug panel".into();
        toggle.toggle = 1;
        let mut button = MenuRow::new();
        button.group = "Microphone and speakers".into();
        button.label = "Test the speakers".into();
        button.value = "Play".into();
        button.button = true;
        let mut meter = MenuRow::new();
        meter.group = "Microphone and speakers".into();
        meter.label = "Microphone level".into();
        meter.meter = 0.5;
        meter.mark = 0.2;
        let mut plain = MenuRow::new();
        plain.group = "Resource: foo".into();
        plain.label = "Show HUD".into();
        plain.toggle = 0;
        plain.plain = true;
        let v = view(vec![toggle, button, meter, plain]);
        let t_owned: Vec<String> = texts(&render(&v)).into_iter().map(str::to_string).collect();
        for expected in ["ON", "PLAY", "MICROPHONE AND SPEAKERS", "Show HUD", "OFF", "Resource: foo"] {
            assert!(t_owned.iter().any(|s| s == expected), "missing {expected:?} in {t_owned:?}");
        }
        let mut many = MenuView::default();
        many.title = "DEBUG \u{00b7} TESTS".into();
        many.key_name = "F1".into();
        many.pages = "TAB SERVERS".into();
        for i in 0..40 {
            many.rows.push(MenuRow {
                group: format!("Group {}", i / 8),
                label: format!("Row {i}"),
                value: format!("Value {i}"),
                ..MenuRow::default()
            });
        }
        many.sel = 30;
        let list = render(&many);
        let t = texts(&list);
        assert!(t.contains(&"\u{2191} MORE"), "{t:?}");
        assert!(t.contains(&"\u{2193} MORE"), "{t:?}");
        assert!(t.contains(&"Row 30"), "{t:?}");
        assert!(!t.contains(&"Row 0"), "{t:?}");
    }

    #[test]
    fn menu_scroll_window_keeps_selected_row_inside_the_screen() {
        let mut v = MenuView::default();
        for i in 0..60 {
            v.rows.push(MenuRow {
                group: "G".into(),
                label: format!("Row {i}"),
                value: "v".into(),
                hint: format!("Hint {i}"),
                ..MenuRow::default()
            });
        }
        v.sel = 0;
        let top = render(&v);
        let tt = texts(&top);
        assert!(tt.contains(&"Row 0"), "{tt:?}");
        assert!(tt.contains(&"\u{2193} MORE"), "{tt:?}");
        assert!(!tt.contains(&"\u{2191} MORE"), "{tt:?}");
        v.sel = 59;
        let bottom = render(&v);
        let tb = texts(&bottom);
        assert!(tb.contains(&"Row 59"), "{tb:?}");
        assert!(tb.contains(&"Hint 59"), "{tb:?}");
        assert!(tb.contains(&"\u{2191} MORE"), "{tb:?}");
        assert!(!tb.contains(&"\u{2193} MORE"), "{tb:?}");
    }

    #[test]
    fn empty_menu_draws_frame_without_hint() {
        let list = render(&MenuView::default());
        let t = texts(&list);
        assert!(t.contains(&"SETTINGS"));
        assert!(!t.iter().any(|s| s.contains("MORE")));
    }
}
