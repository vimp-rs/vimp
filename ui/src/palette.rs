pub const NIGHT0: u32 = 0x0B0914;
pub const NIGHT2: u32 = 0x1C1730;
pub const FLAMINGO: u32 = 0xFF4F8B;
pub const SUNSET: u32 = 0xFF9A4D;
pub const AQUA: u32 = 0x27D3C3;
pub const SUN: u32 = 0xFFD166;
pub const SAND: u32 = 0xFFF3E4;
pub const MIST: u32 = 0xA99FC2;
pub const MIST2: u32 = 0x6F668C;
pub const OK: u32 = 0x3EE0A1;
pub const WARN: u32 = 0xFFC247;
pub const DANGER: u32 = 0xFF5A3C;

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub night0: u32,
    pub night2: u32,
    pub flamingo: u32,
    pub sunset: u32,
    pub aqua: u32,
    pub sun: u32,
    pub sand: u32,
    pub mist: u32,
    pub mist2: u32,
    pub ok: u32,
    pub warn: u32,
    pub danger: u32,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            night0: NIGHT0,
            night2: NIGHT2,
            flamingo: FLAMINGO,
            sunset: SUNSET,
            aqua: AQUA,
            sun: SUN,
            sand: SAND,
            mist: MIST,
            mist2: MIST2,
            ok: OK,
            warn: WARN,
            danger: DANGER,
        }
    }
}

impl Theme {
    pub fn set_colour(&mut self, name: &str, rgb: u32) -> bool {
        let rgb = rgb & 0xFFFFFF;
        let slot = match name {
            "night0" => &mut self.night0,
            "night2" => &mut self.night2,
            "flamingo" => &mut self.flamingo,
            "sunset" => &mut self.sunset,
            "aqua" => &mut self.aqua,
            "sun" => &mut self.sun,
            "sand" => &mut self.sand,
            "mist" => &mut self.mist,
            "mist2" => &mut self.mist2,
            "ok" => &mut self.ok,
            "warn" => &mut self.warn,
            "danger" => &mut self.danger,
            _ => return false,
        };
        *slot = rgb;
        true
    }

    pub fn health_colour(&self, f: f32) -> u32 {
        if f > 0.6 {
            self.ok
        } else if f > 0.3 {
            self.warn
        } else {
            self.danger
        }
    }

    pub fn ping_colour(&self, ms: i32) -> u32 {
        if ms < 80 {
            self.ok
        } else if ms < 160 {
            self.warn
        } else {
            self.danger
        }
    }

    pub fn name_colour(&self, id: u32) -> u32 {
        match id % 4 {
            0 => self.aqua,
            1 => self.sunset,
            2 => self.flamingo,
            _ => self.sun,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(rgb: u32) -> Self {
        Color {
            r: ((rgb >> 16) & 0xFF) as u8,
            g: ((rgb >> 8) & 0xFF) as u8,
            b: (rgb & 0xFF) as u8,
            a: 255,
        }
    }

    pub fn rgba(rgb: u32, a: f32) -> Self {
        let mut c = Color::rgb(rgb);
        c.a = (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        c
    }

    pub fn with_opacity(self, a: f32) -> Self {
        let alpha = (f32::from(self.a) / 255.0) * a.clamp(0.0, 1.0);
        Color { a: (alpha * 255.0 + 0.5) as u8, ..self }
    }

    pub fn is_visible(&self) -> bool {
        self.a > 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Font {
    Semi,
    Bold,
    XBold,
    BlackIt,
    Plain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub struct TextStyle {
    pub size: f32,
    pub font: Font,
    pub rgb: u32,
    pub a: f32,
    pub align: Align,
    pub shadow: bool,
    pub track: i32,
}

impl TextStyle {
    pub fn new(size: f32, font: Font, rgb: u32) -> Self {
        TextStyle { size, font, rgb, a: 1.0, align: Align::Left, shadow: true, track: 0 }
    }

    pub fn alpha(mut self, a: f32) -> Self {
        self.a = a;
        self
    }

    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub fn no_shadow(mut self) -> Self {
        self.shadow = false;
        self
    }

    pub fn track(mut self, track: i32) -> Self {
        self.track = track;
        self
    }
}
