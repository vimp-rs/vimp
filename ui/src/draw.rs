use crate::metrics::{measure, plain_measure, px_of, Metrics};
use crate::palette::{Align, Color, Font, TextStyle, Theme};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub width: i32,
    pub height: i32,
    pub scale: f32,
}

impl Viewport {
    pub fn new(width: i32, height: i32, scale: f32) -> Self {
        Viewport { width: width.max(320), height: height.max(200), scale }
    }

    pub fn unit(&self) -> f32 {
        self.height as f32 / 1080.0 * self.scale
    }

    pub fn u(&self, v: f32) -> f32 {
        (v * self.unit()).round()
    }
}

impl Default for Viewport {
    fn default() -> Self {
        Viewport::new(1920, 1080, 1.0)
    }
}

pub fn lean(h: f32) -> f32 {
    (h * 0.2126).round()
}

#[derive(Clone, Debug, PartialEq)]
pub enum DrawOp {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Color,
    },
    Quad {
        points: [[f32; 2]; 4],
        color: Color,
    },
    Triangle {
        points: [[f32; 2]; 3],
        color: Color,
    },
    Text {
        text: String,
        x: f32,
        y: f32,
        px: i32,
        font: Font,
        color: Color,
        tracking: i32,
        shadow: bool,
        advance: f32,
    },
}

#[derive(Clone, Debug, Default)]
pub struct DrawList {
    pub viewport: Viewport,
    ops: Vec<DrawOp>,
}

impl DrawList {
    pub fn new(viewport: Viewport) -> Self {
        DrawList { viewport, ops: Vec::new() }
    }

    pub fn ops(&self) -> &[DrawOp] {
        &self.ops
    }

    pub fn len(&self) -> usize {
        self.ops.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    pub fn clear(&mut self) {
        self.ops.clear();
    }

    pub fn push(&mut self, op: DrawOp) {
        self.ops.push(op);
    }

    pub fn rects(&self) -> impl Iterator<Item = &DrawOp> {
        self.ops.iter().filter(|op| matches!(op, DrawOp::Rect { .. }))
    }

    pub fn texts(&self) -> impl Iterator<Item = &DrawOp> {
        self.ops.iter().filter(|op| matches!(op, DrawOp::Text { .. }))
    }
}

pub struct Painter<'a> {
    pub list: &'a mut DrawList,
    pub view: Viewport,
    pub theme: &'a Theme,
    pub now: u64,
    pub metrics: &'a dyn Metrics,
}

impl<'a> Painter<'a> {
    pub fn new(list: &'a mut DrawList, theme: &'a Theme, now: u64, metrics: &'a dyn Metrics) -> Self {
        let view = list.viewport;
        Painter { list, view, theme, now, metrics }
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: u32, a: f32) {
        if w <= 0.0 || h <= 0.0 || a <= 0.003 {
            return;
        }
        let color = Color::rgba(rgb, a);
        if !color.is_visible() {
            return;
        }
        self.list.ops.push(DrawOp::Rect { x, y, w, h, color });
    }

    pub fn slant(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: u32, a: f32) {
        if w <= 0.0 || h <= 0.0 || a <= 0.003 {
            return;
        }
        let color = Color::rgba(rgb, a);
        if !color.is_visible() {
            return;
        }
        let iw = w.round();
        let ih = h.round();
        let x = x.round();
        let y = y.round();
        let l = lean(ih);
        let points = [[x + l, y], [x + iw, y], [x + iw - l, y + ih], [x, y + ih]];
        self.list.ops.push(DrawOp::Quad { points, color });
    }

    pub fn plate(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: u32, a: f32) {
        if w <= 0.0 || h <= 0.0 || a <= 0.003 {
            return;
        }
        let color = Color::rgba(rgb, a);
        if !color.is_visible() {
            return;
        }
        let x = x.round();
        let y = y.round();
        let w = w.round();
        let h = h.round();
        let l = lean(h);
        if w - l > 0.0 {
            self.list.ops.push(DrawOp::Rect { x, y, w: w - l, h, color });
        }
        let points = [[x + w - l, y], [x + w, y], [x + w - l, y + h]];
        self.list.ops.push(DrawOp::Triangle { points, color });
    }

    pub fn stripe(&mut self, x: f32, y: f32, w: f32, h: f32, a: f32) {
        let gap = self.view.u(3.0);
        let unit = (w - 2.0 * gap) / 8.0;
        let w1 = (unit * 5.0).round();
        let w2 = (unit * 2.0).round();
        let w3 = w - w1 - w2 - 2.0 * gap;
        let (c1, c2, c3) = (self.theme.flamingo, self.theme.sunset, self.theme.aqua);
        self.slant(x, y, w1, h, c1, a);
        self.slant(x + w1 + gap, y, w2, h, c2, a);
        self.slant(x + w1 + w2 + 2.0 * gap, y, w3, h, c3, a);
    }

    pub fn dot(&mut self, cx: f32, cy: f32, d: f32, rgb: u32, a: f32) {
        self.slant(cx - d / 2.0 - lean(d) / 2.0, cy - d / 2.0, d + lean(d), d, rgb, a);
    }

    pub fn measure(&self, s: &str, size: f32, font: Font, track: i32) -> f32 {
        measure(self.metrics, s, size, font, track)
    }

    pub fn plain_measure(&self, s: &str, size: f32) -> f32 {
        plain_measure(self.metrics, s, size)
    }

    pub fn text(&mut self, s: &str, x: f32, y: f32, style: TextStyle) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        let px = px_of(style.size).max(6);
        let adv = self.metrics.advance(s, style.font, px, style.track);
        let left = match style.align {
            Align::Left => x,
            Align::Center => x - adv / 2.0,
            Align::Right => x - adv,
        }
        .round();
        let y = y.round();
        let color = Color::rgba(style.rgb, style.a);
        if color.is_visible() {
            self.list.ops.push(DrawOp::Text {
                text: s.to_string(),
                x: left,
                y,
                px,
                font: style.font,
                color,
                tracking: style.track,
                shadow: style.shadow,
                advance: adv,
            });
        }
        adv
    }

    pub fn plain(&mut self, s: &str, x: f32, y: f32, size: f32, rgb: u32, a: f32) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        let px = size.round().max(6.0) as i32;
        let shadow = Color::rgba(0x000000, 0.75 * a);
        if shadow.is_visible() {
            self.list.ops.push(DrawOp::Text {
                text: s.to_string(),
                x: x + 1.0,
                y: y + 1.0,
                px,
                font: Font::Plain,
                color: shadow,
                tracking: 0,
                shadow: false,
                advance: self.metrics.plain_advance(s, px),
            });
        }
        let color = Color::rgba(rgb, a);
        if color.is_visible() {
            self.list.ops.push(DrawOp::Text {
                text: s.to_string(),
                x,
                y,
                px,
                font: Font::Plain,
                color,
                tracking: 0,
                shadow: false,
                advance: self.metrics.plain_advance(s, px),
            });
        }
        self.metrics.plain_advance(s, px)
    }
}
