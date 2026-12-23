use std::path::PathBuf;

use vimp_ui::{Color, DrawList, DrawOp, Font, Viewport};

#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub px: i32,
    pub font: Font,
    pub color: Color,
    pub tracking: i32,
    pub shadow: bool,
    pub advance: f32,
    pub align: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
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
    Text(TextRun),
    Image {
        texture: i32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        opacity: f32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    viewport: Viewport,
    items: Vec<Item>,
    textures: Vec<PathBuf>,
}

impl Default for Scene {
    fn default() -> Self {
        Scene::new(Viewport::default())
    }
}

impl Scene {
    pub fn new(viewport: Viewport) -> Self {
        Scene {
            viewport,
            items: Vec::new(),
            textures: Vec::new(),
        }
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    pub fn set_viewport(&mut self, viewport: Viewport) {
        self.viewport = viewport;
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn textures(&self) -> &[PathBuf] {
        &self.textures
    }

    pub fn set_textures(&mut self, textures: Vec<PathBuf>) {
        self.textures = textures;
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn push(&mut self, item: Item) {
        self.items.push(item);
    }

    pub fn push_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        if w <= 0.0 || h <= 0.0 || !color.is_visible() {
            return;
        }
        self.items.push(Item::Rect { x, y, w, h, color });
    }

    pub fn extend_draw_list(&mut self, list: &DrawList) {
        for op in list.ops() {
            self.items.push(match op {
                DrawOp::Rect { x, y, w, h, color } => Item::Rect {
                    x: *x,
                    y: *y,
                    w: *w,
                    h: *h,
                    color: *color,
                },
                DrawOp::Quad { points, color } => Item::Quad {
                    points: *points,
                    color: *color,
                },
                DrawOp::Triangle { points, color } => Item::Triangle {
                    points: *points,
                    color: *color,
                },
                DrawOp::Text {
                    text,
                    x,
                    y,
                    px,
                    font,
                    color,
                    tracking,
                    shadow,
                    advance,
                } => Item::Text(TextRun {
                    text: text.clone(),
                    x: *x,
                    y: *y,
                    px: *px,
                    font: *font,
                    color: *color,
                    tracking: *tracking,
                    shadow: *shadow,
                    advance: *advance,
                    align: 0,
                }),
            });
        }
    }

    pub fn from_draw_list(list: &DrawList) -> Self {
        let mut scene = Scene::new(list.viewport);
        scene.extend_draw_list(list);
        scene
    }

    pub fn push_overlay_rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgba: u32) {
        let color = color_from_rgba(rgba);
        self.push_rect(
            x * self.viewport.width as f32,
            y * self.viewport.height as f32,
            w * self.viewport.width as f32,
            h * self.viewport.height as f32,
            color,
        );
    }

    pub fn push_overlay_text(&mut self, text: &str, x: f32, y: f32, size: f32, rgba: u32, align: i32) {
        if text.is_empty() || size <= 0.0 || !size.is_finite() {
            return;
        }
        let color = color_from_rgba(rgba);
        if !color.is_visible() {
            return;
        }
        let px = (size * self.viewport.height as f32).round().max(6.0) as i32;
        self.items.push(Item::Text(TextRun {
            text: text.to_string(),
            x: x * self.viewport.width as f32,
            y: y * self.viewport.height as f32,
            px,
            font: Font::Plain,
            color,
            tracking: 0,
            shadow: false,
            advance: 0.0,
            align,
        }));
    }

    pub fn push_overlay_image(&mut self, texture: i32, x: f32, y: f32, w: f32, h: f32, opacity: u8) {
        if texture < 0 || opacity == 0 || w <= 0.0 || h <= 0.0 {
            return;
        }
        self.items.push(Item::Image {
            texture,
            x: x * self.viewport.width as f32,
            y: y * self.viewport.height as f32,
            w: w * self.viewport.width as f32,
            h: h * self.viewport.height as f32,
            opacity: f32::from(opacity) / 255.0,
        });
    }
}

pub fn color_from_rgba(rgba: u32) -> Color {
    Color {
        r: ((rgba >> 24) & 0xFF) as u8,
        g: ((rgba >> 16) & 0xFF) as u8,
        b: ((rgba >> 8) & 0xFF) as u8,
        a: (rgba & 0xFF) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vimp_ui::{ApproxMetrics, Painter, TextStyle, Theme};

    #[test]
    fn rgba_keeps_channel_order() {
        assert_eq!(
            color_from_rgba(0x112233FF),
            Color { r: 0x11, g: 0x22, b: 0x33, a: 0xFF }
        );
        assert_eq!(
            color_from_rgba(0xFF4F8B80),
            Color { r: 0xFF, g: 0x4F, b: 0x8B, a: 0x80 }
        );
    }

    #[test]
    fn draw_list_keeps_pixels_and_colors() {
        let view = Viewport::new(1600, 900, 1.0);
        let mut list = DrawList::new(view);
        let theme = Theme::default();
        let metrics = ApproxMetrics;
        {
            let mut p = Painter::new(&mut list, &theme, 0, &metrics);
            p.rect(10.0, 20.0, 100.0, 40.0, theme.aqua, 0.5);
            p.plate(50.0, 60.0, 200.0, 30.0, theme.night0, 0.78);
            p.text("VI:MP", 100.0, 12.0, TextStyle::new(24.0, Font::XBold, theme.sand));
        }
        let scene = Scene::from_draw_list(&list);
        assert_eq!(scene.viewport(), view);
        assert_eq!(scene.len(), list.len());
        match &scene.items()[0] {
            Item::Rect { x, y, w, h, color } => {
                assert_eq!((*x, *y, *w, *h), (10.0, 20.0, 100.0, 40.0));
                assert_eq!(color.a, Color::rgba(theme.aqua, 0.5).a);
                assert_eq!((color.r, color.g, color.b), (0x27, 0xD3, 0xC3));
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(matches!(scene.items()[1], Item::Rect { .. }));
        assert!(matches!(scene.items()[2], Item::Triangle { .. }));
        match scene.items().last().unwrap() {
            Item::Text(run) => {
                assert_eq!(run.text, "VI:MP");
                assert_eq!(run.font, Font::XBold);
                assert_eq!(run.px, 24);
                assert!(run.shadow);
                assert_eq!(run.align, 0);
                assert_eq!(run.x.round(), 100.0);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn overlay_items_scale_to_viewport_pixels() {
        let mut scene = Scene::new(Viewport::new(1600, 900, 1.0));
        scene.push_overlay_rect(0.25, 0.5, 0.1, 0.2, 0x112233FF);
        scene.push_overlay_rect(0.0, 0.0, 0.1, 0.1, 0x11223300);
        scene.push_overlay_rect(0.0, 0.0, 0.0, 0.1, 0x112233FF);
        scene.push_overlay_text("hi", 0.026, 0.5, 0.05, 0x12345680, 2);
        scene.push_overlay_text("", 0.0, 0.0, 0.05, 0xFFFFFFFF, 0);
        scene.push_overlay_text("zero", 0.0, 0.0, 0.0, 0xFFFFFFFF, 0);
        scene.push_overlay_image(0, 0.1, 0.2, 0.3, 0.4, 128);
        scene.push_overlay_image(-1, 0.1, 0.2, 0.3, 0.4, 128);
        scene.push_overlay_image(0, 0.1, 0.2, 0.3, 0.4, 0);
        assert_eq!(scene.len(), 3);
        assert_eq!(
            scene.items()[0],
            Item::Rect {
                x: 400.0,
                y: 450.0,
                w: 160.0,
                h: 180.0,
                color: Color { r: 0x11, g: 0x22, b: 0x33, a: 0xFF }
            }
        );
        match &scene.items()[1] {
            Item::Text(run) => {
                assert_eq!(run.text, "hi");
                assert_eq!(run.x, 0.026 * 1600.0);
                assert_eq!(run.y, 450.0);
                assert_eq!(run.px, 45);
                assert_eq!(run.font, Font::Plain);
                assert!(!run.shadow);
                assert_eq!(run.align, 2);
                assert_eq!(run.color, Color { r: 0x12, g: 0x34, b: 0x56, a: 0x80 });
            }
            other => panic!("unexpected {other:?}"),
        }
        match &scene.items()[2] {
            Item::Image { texture, x, y, w, h, opacity } => {
                assert_eq!(*texture, 0);
                assert_eq!((*x, *y, *h), (160.0, 180.0, 360.0));
                assert!((*w - 480.0).abs() < 1e-3, "w {w}");
                assert!((*opacity - 128.0 / 255.0).abs() < 1e-6);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn small_overlay_text_gets_a_six_pixel_floor() {
        let mut scene = Scene::new(Viewport::new(1280, 720, 1.0));
        scene.push_overlay_text("x", 0.0, 0.0, 0.001, 0xFFFFFFFF, 0);
        match &scene.items()[0] {
            Item::Text(run) => assert_eq!(run.px, 6),
            other => panic!("unexpected {other:?}"),
        }
    }
}
