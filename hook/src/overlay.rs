use std::path::PathBuf;

pub const TOAST_MS: u64 = 4_500;
pub const TOAST_FADE_MS: u64 = 400;
pub const TOAST_MAX: usize = 5;
pub const TOAST_START_Y: f32 = 0.86;
pub const TOAST_STEP_Y: f32 = 0.046;

const TOAST_PLATE: u32 = 0x0E11_18E8;
const TOAST_STRIPE: u32 = 0xFF3E_9AFF;
const TOAST_TEXT: u32 = 0xF2F2_F7FF;

#[derive(Clone, Debug, PartialEq)]
pub enum OverlayItem {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rgba: u32,
    },
    Text {
        text: String,
        x: f32,
        y: f32,
        size: f32,
        rgba: u32,
        align: i32,
    },
    Image {
        texture: i32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        opacity: u8,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    pub text: String,
    pub until: u64,
}

#[derive(Debug, Default)]
pub struct OverlayState {
    building: Vec<OverlayItem>,
    published: Vec<OverlayItem>,
    dirty: bool,
    toasts: Vec<Toast>,
    textures: Vec<PathBuf>,
}

impl OverlayState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn building(&self) -> &[OverlayItem] {
        &self.building
    }

    pub fn published(&self) -> &[OverlayItem] {
        &self.published
    }

    pub fn toasts(&self) -> &[Toast] {
        &self.toasts
    }

    pub fn textures(&self) -> &[PathBuf] {
        &self.textures
    }

    pub fn begin(&mut self) {
        self.building.clear();
    }

    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn draw_rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgba: u32) {
        if rgba & 0xFF == 0 {
            return;
        }
        self.building.push(OverlayItem::Rect { x, y, w, h, rgba });
    }

    pub fn draw_text(&mut self, text: &str, x: f32, y: f32, size: f32, rgba: u32, align: i32) {
        if text.is_empty() || rgba & 0xFF == 0 {
            return;
        }
        self.building.push(OverlayItem::Text {
            text: text.to_string(),
            x,
            y,
            size,
            rgba,
            align,
        });
    }

    pub fn register_texture(&mut self, path: PathBuf) -> i32 {
        self.textures.push(path);
        (self.textures.len() - 1) as i32
    }

    pub fn draw_image(&mut self, texture: i32, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        let clamped = opacity.clamp(0.0, 1.0);
        let alpha = (clamped * 255.0 + 0.5) as u32;
        if texture < 0 || alpha == 0 {
            return;
        }
        self.building.push(OverlayItem::Image {
            texture,
            x,
            y,
            w,
            h,
            opacity: alpha as u8,
        });
    }

    pub fn notify(&mut self, text: &str, now: u64) {
        if text.is_empty() {
            return;
        }
        if self.toasts.len() >= TOAST_MAX {
            self.toasts.remove(0);
        }
        self.toasts.push(Toast {
            text: text.to_string(),
            until: now.saturating_add(TOAST_MS),
        });
    }

    pub fn append_toasts(&mut self, now: u64) {
        self.toasts.retain(|toast| now < toast.until);
        let mut y = TOAST_START_Y;
        for index in (0..self.toasts.len()).rev() {
            let until = self.toasts[index].until;
            let text = self.toasts[index].text.clone();
            let left = until - now;
            let fade = if left < TOAST_FADE_MS {
                left as f32 / TOAST_FADE_MS as f32
            } else {
                1.0
            };
            self.draw_rect(0.015, y, 0.30, 0.040, scaled_alpha(TOAST_PLATE, fade));
            self.draw_rect(0.015, y, 0.004, 0.040, scaled_alpha(TOAST_STRIPE, fade));
            self.draw_text(
                &text,
                0.026,
                y + 0.009,
                0.019,
                scaled_alpha(TOAST_TEXT, fade),
                0,
            );
            y -= TOAST_STEP_Y;
        }
    }

    pub fn end_frame(&mut self) -> bool {
        if self.building == self.published {
            return false;
        }
        std::mem::swap(&mut self.published, &mut self.building);
        self.dirty = true;
        true
    }
}

fn scaled_alpha(rgba: u32, fade: f32) -> u32 {
    let alpha = ((rgba & 0xFF) as f32 * fade) as u32;
    (rgba & 0xFFFF_FF00) | (alpha & 0xFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_text_image_respect_alpha_and_clip_opacity() {
        let mut o = OverlayState::new();
        o.begin();
        o.draw_rect(0.1, 0.2, 0.3, 0.4, 0x11223300);
        o.draw_rect(0.1, 0.2, 0.3, 0.4, 0x112233FF);
        o.draw_text("", 0.0, 0.0, 0.1, 0xFFFFFFFF, 0);
        o.draw_text("hi", 0.0, 0.0, 0.1, 0xFFFFFF00, 0);
        o.draw_text("hi", 0.0, 0.0, 0.1, 0x12345680, 2);
        assert_eq!(o.building().len(), 2);
        assert_eq!(
            o.building()[0],
            OverlayItem::Rect { x: 0.1, y: 0.2, w: 0.3, h: 0.4, rgba: 0x112233FF }
        );
        assert_eq!(
            o.building()[1],
            OverlayItem::Text {
                text: "hi".into(),
                x: 0.0,
                y: 0.0,
                size: 0.1,
                rgba: 0x12345680,
                align: 2
            }
        );
        o.draw_image(-1, 0.0, 0.0, 0.1, 0.1, 1.0);
        o.draw_image(0, 0.0, 0.0, 0.1, 0.1, 0.0);
        o.draw_image(0, 0.0, 0.0, 0.1, 0.1, 0.5);
        o.draw_image(3, 0.0, 0.0, 0.1, 0.1, 2.0);
        assert_eq!(o.building().len(), 4);
        assert_eq!(
            o.building()[2],
            OverlayItem::Image { texture: 0, x: 0.0, y: 0.0, w: 0.1, h: 0.1, opacity: 128 }
        );
        assert_eq!(
            o.building()[3],
            OverlayItem::Image { texture: 3, x: 0.0, y: 0.0, w: 0.1, h: 0.1, opacity: 255 }
        );
    }

    #[test]
    fn frame_publish_compares_building_and_published() {
        let mut o = OverlayState::new();
        o.begin();
        o.draw_rect(0.0, 0.0, 0.1, 0.1, 0xFFFFFFFF);
        assert!(o.end_frame());
        assert!(o.dirty());
        assert_eq!(o.published().len(), 1);
        assert!(o.building().is_empty());
        o.begin();
        o.draw_rect(0.0, 0.0, 0.1, 0.1, 0xFFFFFFFF);
        assert!(!o.end_frame());
        assert_eq!(o.published().len(), 1);
        o.begin();
        o.draw_rect(0.0, 0.0, 0.1, 0.1, 0xFFFFFFFE);
        assert!(o.end_frame());
        assert_eq!(
            o.published()[0],
            OverlayItem::Rect { x: 0.0, y: 0.0, w: 0.1, h: 0.1, rgba: 0xFFFFFFFE }
        );
    }

    #[test]
    fn textures_are_indexed_in_order() {
        let mut o = OverlayState::new();
        assert_eq!(o.register_texture(PathBuf::from("a.png")), 0);
        assert_eq!(o.register_texture(PathBuf::from("b.png")), 1);
        assert_eq!(o.textures().len(), 2);
        assert_eq!(o.textures()[1], PathBuf::from("b.png"));
    }

    #[test]
    fn notifications_keep_five_and_emit_newest_at_bottom() {
        let mut o = OverlayState::new();
        o.notify("", 0);
        assert!(o.toasts().is_empty());
        for i in 0..6 {
            o.notify(&format!("T{i}"), i);
        }
        assert_eq!(o.toasts().len(), 5);
        assert_eq!(o.toasts()[0].text, "T1");
        assert_eq!(o.toasts()[4].text, "T5");
        assert_eq!(o.toasts()[4].until, 5 + TOAST_MS);
        o.begin();
        o.append_toasts(100);
        assert_eq!(o.building().len(), 15);
        match &o.building()[0] {
            OverlayItem::Rect { x, y, w, h, rgba } => {
                assert_eq!((*x, *y, *w, *h), (0.015, 0.86, 0.30, 0.040));
                assert_eq!(*rgba, TOAST_PLATE);
            }
            other => panic!("unexpected {other:?}"),
        }
        match &o.building()[2] {
            OverlayItem::Text { text, x, y, size, rgba, align } => {
                assert_eq!(text, "T5");
                assert_eq!((*x, (*y * 1000.0).round() as i32), (0.026, 869));
                assert_eq!(*size, 0.019);
                assert_eq!(*rgba, TOAST_TEXT);
                assert_eq!(*align, 0);
            }
            other => panic!("unexpected {other:?}"),
        }
        match &o.building()[14] {
            OverlayItem::Text { text, y, .. } => {
                assert_eq!(text, "T1");
                assert!((*y - (0.86 - 4.0 * TOAST_STEP_Y + 0.009)).abs() < 1e-6);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn toasts_fade_and_expire() {
        let mut o = OverlayState::new();
        o.notify("hold", 0);
        o.begin();
        o.append_toasts(TOAST_MS - 200);
        let alpha_at = |item: &OverlayItem| match item {
            OverlayItem::Rect { rgba, .. } => *rgba & 0xFF,
            OverlayItem::Text { rgba, .. } => *rgba & 0xFF,
            _ => 0,
        };
        assert_eq!(alpha_at(&o.building()[0]), ((0xE8u32 as f32) * 0.5) as u32);
        assert_eq!(alpha_at(&o.building()[1]), ((0xFFu32 as f32) * 0.5) as u32);
        assert_eq!(alpha_at(&o.building()[2]), ((0xFFu32 as f32) * 0.5) as u32);
        o.begin();
        o.append_toasts(TOAST_MS);
        assert!(o.building().is_empty());
        assert!(o.toasts().is_empty());
    }
}
