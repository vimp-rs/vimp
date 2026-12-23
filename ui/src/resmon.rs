use std::borrow::Cow;

use crate::draw::Painter;
use crate::palette::{Font, TextStyle};

pub const ROWS_SHOWN: usize = 14;

#[derive(Debug, Clone, PartialEq)]
pub struct ResmonRow {
    pub name: String,
    pub ms: f32,
    pub peak_ms: f32,
    pub kb: u32,
}

pub fn mem_text(kb: u32) -> String {
    if kb < 1024 {
        format!("{kb} KiB")
    } else {
        format!("{:.1} MiB", f64::from(kb) / 1024.0)
    }
}

pub fn ms_text(ms: f32) -> String {
    if ms <= 0.0 {
        "0 ms".to_string()
    } else if ms < 0.01 {
        "<0.01 ms".to_string()
    } else {
        format!("{ms:.2} ms")
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ResmonTable<'a> {
    pub title: &'a str,
    pub unit: &'a str,
    pub rows: &'a [ResmonRow],
    pub empty: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub struct ResmonView<'a> {
    pub local: ResmonTable<'a>,
    pub server: ResmonTable<'a>,
    pub console_open: bool,
}

fn table_height(unit: impl Fn(f32) -> f32, rows: usize) -> f32 {
    let row_h = unit(20.0);
    let content = if rows == 0 { 1 } else { rows.min(ROWS_SHOWN) + 1 };
    unit(4.0) + row_h * (1 + content) as f32
}

fn panel_height(unit: impl Fn(f32) -> f32, local_rows: usize, server_rows: usize) -> f32 {
    unit(8.0) + unit(30.0) + table_height(&unit, local_rows) + unit(8.0) + table_height(&unit, server_rows) + unit(8.0)
}

fn short_name(name: &str) -> Cow<'_, str> {
    if name.chars().nth(26).is_some() {
        let mut out: String = name.chars().take(25).collect();
        out.push('~');
        Cow::Owned(out)
    } else {
        Cow::Borrowed(name)
    }
}

fn right_plain(p: &mut Painter, text: &str, at: f32, y: f32, px: f32, rgb: u32) {
    let w = p.plain_measure(text, px);
    p.plain(text, at - w, y, px, rgb, 1.0);
}

fn table(p: &mut Painter, x: f32, y: &mut f32, w: f32, view: &ResmonTable) {
    let unit_scale = p.view.unit();
    let unit = |v: f32| (v * unit_scale).round();
    let px = unit(15.0);
    let row_h = unit(20.0);
    let c_mem = x + w - unit(12.0);
    let c_peak = c_mem - unit(96.0);
    let c_ms = c_peak - unit(86.0);
    let (aqua, sand, mist, mist2, warn, danger) =
        (p.theme.aqua, p.theme.sand, p.theme.mist, p.theme.mist2, p.theme.warn, p.theme.danger);
    p.text(
        view.title,
        x + unit(12.0),
        *y,
        TextStyle::new(unit(14.0), Font::XBold, aqua).no_shadow().track(100),
    );
    *y += unit(4.0);
    right_plain(p, view.unit, c_ms, *y, px, mist2);
    right_plain(p, "peak", c_peak, *y, px, mist2);
    right_plain(p, "memory", c_mem, *y, px, mist2);
    *y += row_h;
    if view.rows.is_empty() {
        p.plain(view.empty, x + unit(12.0), *y, px, mist, 1.0);
        *y += row_h;
        return;
    }
    let mut total_ms = 0.0f32;
    let mut total_kb = 0u64;
    for (shown, row) in view.rows.iter().enumerate() {
        total_ms += row.ms;
        total_kb += u64::from(row.kb);
        if shown >= ROWS_SHOWN {
            continue;
        }
        let name = short_name(&row.name);
        p.plain(&name, x + unit(12.0), *y, px, sand, 1.0);
        let ms_colour = if row.ms >= 1.0 {
            danger
        } else if row.ms >= 0.3 {
            warn
        } else {
            sand
        };
        right_plain(p, &ms_text(row.ms), c_ms, *y, px, ms_colour);
        right_plain(p, &ms_text(row.peak_ms), c_peak, *y, px, mist);
        right_plain(p, &mem_text(row.kb), c_mem, *y, px, mist);
        *y += row_h;
    }
    let label = if view.rows.len() > ROWS_SHOWN {
        format!("{} resource(s) (the {} busiest shown)", view.rows.len(), ROWS_SHOWN)
    } else {
        format!("{} resource(s)", view.rows.len())
    };
    p.plain(&label, x + unit(12.0), *y, px, mist2, 1.0);
    right_plain(p, &ms_text(total_ms), c_ms, *y, px, mist);
    let capped = total_kb.min(u64::from(u32::MAX)) as u32;
    right_plain(p, &mem_text(capped), c_mem, *y, px, mist);
    *y += row_h;
}

pub fn resmon_panel(p: &mut Painter, view: &ResmonView) {
    let unit_scale = p.view.unit();
    let unit = |v: f32| (v * unit_scale).round();
    let view_w = p.view.width as f32;
    let view_h = p.view.height as f32;
    let w = unit(470.0);
    let x = view_w - w - unit(24.0);
    let top = if view.console_open {
        unit(16.0) + (view_h * 0.44).round() + unit(12.0)
    } else {
        (view_h * 0.36).round()
    };
    let h = panel_height(unit, view.local.rows.len(), view.server.rows.len());
    let (night0, aqua, sand) = (p.theme.night0, p.theme.aqua, p.theme.sand);
    p.rect(x, top, w, h, night0, 0.86);
    p.rect(x, top, unit(3.0), h, aqua, 1.0);
    let mut y = top + unit(8.0);
    p.text(
        "RESMON",
        x + unit(12.0),
        y,
        TextStyle::new(unit(18.0), Font::BlackIt, sand).no_shadow().track(40),
    );
    y += unit(30.0);
    table(p, x, &mut y, w, &view.local);
    y += unit(8.0);
    table(p, x, &mut y, w, &view.server);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::{DrawList, DrawOp, Viewport};
    use crate::metrics::ApproxMetrics;
    use crate::palette::Theme;

    fn view<'a>(local: ResmonTable<'a>, server: ResmonTable<'a>, console_open: bool) -> ResmonView<'a> {
        ResmonView { local, server, console_open }
    }

    fn draw(v: &ResmonView, width: i32, height: i32) -> DrawList {
        let mut list = DrawList::new(Viewport::new(width, height, 1.0));
        let theme = Theme::default();
        let mut p = Painter::new(&mut list, &theme, 0, &ApproxMetrics);
        resmon_panel(&mut p, v);
        list
    }

    fn main_texts(list: &DrawList) -> Vec<String> {
        list.texts()
            .filter_map(|op| match op {
                DrawOp::Text { text, color, .. } if color.a == 255 => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    fn main_color(list: &DrawList, text: &str) -> Option<u32> {
        let mut found = None;
        for op in list.texts() {
            if let DrawOp::Text { text: t, color, .. } = op {
                if t == text && color.a == 255 {
                    found = Some((u32::from(color.r) << 16) | (u32::from(color.g) << 8) | u32::from(color.b));
                }
            }
        }
        found
    }

    #[test]
    fn formatters_and_short_names_follow_the_console_rules() {
        assert_eq!(mem_text(312), "312 KiB");
        assert_eq!(mem_text(1536), "1.5 MiB");
        assert_eq!(ms_text(0.0), "0 ms");
        assert_eq!(ms_text(0.004), "<0.01 ms");
        assert_eq!(ms_text(1.234), "1.23 ms");
        assert_eq!(short_name("short"), "short");
        let exact: String = "a".repeat(26);
        assert_eq!(short_name(&exact), exact);
        let long = format!("{}!", "a".repeat(26));
        assert_eq!(short_name(&long), format!("{}~", "a".repeat(25)));
    }

    #[test]
    fn panel_draws_header_tables_rows_footer_colours_and_empty_texts() {
        let local_rows = vec![
            ResmonRow { name: "calm".into(), ms: 0.2, peak_ms: 0.4, kb: 512 },
            ResmonRow { name: "warm".into(), ms: 0.5, peak_ms: 0.65, kb: 2048 },
            ResmonRow { name: "hot".into(), ms: 1.5, peak_ms: 1.25, kb: 1024 * 1024 },
            ResmonRow { name: "abcdefghijklmnopqrstuvwxyz0".into(), ms: 0.0, peak_ms: 0.0, kb: 0 },
        ];
        let server_rows = vec![ResmonRow { name: "svc".into(), ms: 2.0, peak_ms: 0.55, kb: 100 }];
        let v = view(
            ResmonTable { title: "THIS GAME", unit: "ms/frame", rows: &local_rows, empty: "no resources running" },
            ResmonTable { title: "SERVER", unit: "ms/s", rows: &server_rows, empty: "asking..." },
            false,
        );
        let list = draw(&v, 1920, 1080);
        let theme = Theme::default();
        let rects: Vec<_> = list
            .rects()
            .filter_map(|op| match op {
                DrawOp::Rect { x, y, w, h, .. } => Some((*x, *y, *w, *h)),
                _ => None,
            })
            .collect();
        let expected_h = panel_height(|x| x, local_rows.len(), server_rows.len());
        assert_eq!(expected_h, 54.0 + (4.0 + 20.0 * 6.0) + (4.0 + 20.0 * 3.0));
        assert_eq!(rects[0], (1426.0, 389.0, 470.0, expected_h));
        assert_eq!(rects[1], (1426.0, 389.0, 3.0, expected_h));
        let texts = main_texts(&list);
        for expected in [
            "RESMON", "THIS GAME", "ms/frame", "peak", "memory", "calm", "0.20 ms", "0.40 ms", "512 KiB", "warm",
            "0.50 ms", "0.65 ms", "2.0 MiB", "hot", "1.50 ms", "1.25 ms", "1024.0 MiB",
            "abcdefghijklmnopqrstuvwxy~", "0 ms", "0 KiB", "4 resource(s)", "2.20 ms", "1026.5 MiB", "SERVER",
            "ms/s", "svc", "2.00 ms", "0.55 ms", "100 KiB", "1 resource(s)",
        ] {
            assert!(texts.iter().any(|t| t == expected), "missing {expected:?} in {texts:?}");
        }
        assert!(!texts.iter().any(|t| t.contains("asking")));
        assert_eq!(main_color(&list, "0.20 ms"), Some(theme.sand));
        assert_eq!(main_color(&list, "0.50 ms"), Some(theme.warn));
        assert_eq!(main_color(&list, "1.50 ms"), Some(theme.danger));
        assert_eq!(main_color(&list, "0.40 ms"), Some(theme.mist));
        assert_eq!(main_color(&list, "0.65 ms"), Some(theme.mist));
        assert_eq!(main_color(&list, "0.55 ms"), Some(theme.mist));
        assert_eq!(main_color(&list, "512 KiB"), Some(theme.mist));
        assert_eq!(main_color(&list, "RESMON"), Some(theme.sand));
        assert_eq!(main_color(&list, "THIS GAME"), Some(theme.aqua));
    }

    #[test]
    fn panel_shows_empty_texts_caps_rows_and_clears_console_when_open() {
        let empty: [ResmonRow; 0] = [];
        let v = view(
            ResmonTable { title: "THIS GAME", unit: "ms/frame", rows: &empty, empty: "measuring..." },
            ResmonTable { title: "SERVER", unit: "ms/s", rows: &empty, empty: "not in a server" },
            true,
        );
        let list = draw(&v, 1920, 1080);
        let first = list.rects().next().unwrap();
        let (x, y, w, h) = match first {
            DrawOp::Rect { x, y, w, h, .. } => (*x, *y, *w, *h),
            _ => panic!("rect"),
        };
        assert_eq!((x, y, w, h), (1426.0, 503.0, 470.0, 142.0));
        let texts = main_texts(&list);
        assert!(texts.iter().any(|t| t == "measuring..."), "{texts:?}");
        assert!(texts.iter().any(|t| t == "not in a server"), "{texts:?}");

        let rows: Vec<ResmonRow> = (0..16)
            .map(|i| ResmonRow { name: format!("r{i:02}"), ms: 0.5, peak_ms: 0.0, kb: 1024 })
            .collect();
        let v = view(
            ResmonTable { title: "THIS GAME", unit: "ms/frame", rows: &rows, empty: "" },
            ResmonTable { title: "SERVER", unit: "ms/s", rows: &empty, empty: "no resources running" },
            false,
        );
        let list = draw(&v, 1920, 1080);
        let texts = main_texts(&list);
        assert!(texts.iter().any(|t| t == "r00"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "r13"), "{texts:?}");
        assert!(!texts.iter().any(|t| t == "r14" || t == "r15"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "16 resource(s) (the 14 busiest shown)"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "8.00 ms"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "16.0 MiB"), "{texts:?}");
    }

    #[test]
    fn panel_scales_with_the_viewport() {
        let empty: [ResmonRow; 0] = [];
        let v = view(
            ResmonTable { title: "THIS GAME", unit: "ms/frame", rows: &empty, empty: "no resources running" },
            ResmonTable { title: "SERVER", unit: "ms/s", rows: &empty, empty: "not in a server" },
            false,
        );
        let mut list = DrawList::new(Viewport::new(1920, 1080, 2.0));
        let theme = Theme::default();
        let mut p = Painter::new(&mut list, &theme, 0, &ApproxMetrics);
        resmon_panel(&mut p, &v);
        let first = list.rects().next().unwrap();
        match first {
            DrawOp::Rect { x, y, w, h, .. } => {
                assert_eq!(*x, 1920.0 - 940.0 - 48.0);
                assert_eq!(*w, 940.0);
                assert_eq!(*y, (1080.0_f32 * 0.36).round());
                assert_eq!(*h, 284.0);
            }
            _ => panic!("rect"),
        }
    }
}
