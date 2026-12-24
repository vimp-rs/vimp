pub const K_MIN_WIDTH: u32 = 64;
pub const K_MAX_WIDTH: u32 = 3840;
pub const K_DEFAULT_WIDTH: u32 = 1280;
pub const K_WAIT_MS: u64 = 5000;
pub const K_LINEAR_WHITE: f32 = 2.5;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Size {
    pub w: u32,
    pub h: u32,
}

pub fn size_for(src_w: u32, src_h: u32, max_width: u32) -> Size {
    if src_w == 0 || src_h == 0 {
        return Size::default();
    }
    let mw = if max_width == 0 { K_DEFAULT_WIDTH } else { max_width }.clamp(K_MIN_WIDTH, K_MAX_WIDTH);
    let w = src_w.min(mw);
    let h = (((src_h as u64 * w as u64) + (src_w as u64) / 2) / src_w as u64).max(1) as u32;
    Size { w, h }
}

pub fn quality_of(q: f64) -> f32 {
    if q > 0.0 && q <= 1.0 {
        q as f32
    } else {
        0.92
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    None,
    Bgra8,
    Rgba8,
    Rgb10,
    Half,
}

pub fn kind_of(format: u32, color_space: u32) -> Kind {
    match format {
        crate::frame_format::FMT_B8G8R8A8_UNORM => Kind::Bgra8,
        crate::frame_format::FMT_R8G8B8A8_UNORM => Kind::Rgba8,
        crate::frame_format::FMT_R10G10B10A2_UNORM => {
            if color_space == crate::frame_format::CS_HDR10 {
                Kind::None
            } else {
                Kind::Rgb10
            }
        }
        crate::frame_format::FMT_R16G16B16A16_FLOAT => Kind::Half,
        _ => Kind::None,
    }
}

pub fn bytes_per_pixel(k: Kind) -> u32 {
    match k {
        Kind::Half => 8,
        Kind::None => 0,
        _ => 4,
    }
}

pub fn half(h: u16) -> f32 {
    let sign = (h >> 15) & 1;
    let exp = (h >> 10) & 0x1F;
    let man = h & 0x3FF;
    let v: f32 = if exp == 0 {
        man as f32 * 2f32.powi(-24)
    } else if exp == 31 {
        if man != 0 {
            0.0
        } else {
            65504.0
        }
    } else {
        (man | 0x400) as f32 * 2f32.powi(exp as i32 - 25)
    };
    if sign != 0 {
        -v
    } else {
        v
    }
}

pub fn srgb(linear: f32) -> u8 {
    if !(linear > 0.0) {
        return 0;
    }
    if linear >= 1.0 {
        return 255;
    }
    let s = if linear <= 0.0031308 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

pub fn pixel(k: Kind, p: &[u8]) -> (u8, u8, u8) {
    match k {
        Kind::Bgra8 => {
            if p.len() < 4 {
                return (0, 0, 0);
            }
            (p[0], p[1], p[2])
        }
        Kind::Rgba8 => {
            if p.len() < 4 {
                return (0, 0, 0);
            }
            (p[2], p[1], p[0])
        }
        Kind::Rgb10 => {
            if p.len() < 4 {
                return (0, 0, 0);
            }
            let v = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
            (
                (((v >> 20) & 0x3FF) >> 2) as u8,
                (((v >> 10) & 0x3FF) >> 2) as u8,
                ((v & 0x3FF) >> 2) as u8,
            )
        }
        Kind::Half => {
            if p.len() < 6 {
                return (0, 0, 0);
            }
            let c0 = u16::from_le_bytes([p[0], p[1]]);
            let c1 = u16::from_le_bytes([p[2], p[3]]);
            let c2 = u16::from_le_bytes([p[4], p[5]]);
            (
                srgb(half(c2) / K_LINEAR_WHITE),
                srgb(half(c1) / K_LINEAR_WHITE),
                srgb(half(c0) / K_LINEAR_WHITE),
            )
        }
        Kind::None => (0, 0, 0),
    }
}

pub fn shrink(k: Kind, src: &[u8], pitch: u32, src_w: u32, src_h: u32, out: Size) -> Vec<u8> {
    let mut dst = vec![0u8; out.w as usize * out.h as usize * 3];
    let bpp = bytes_per_pixel(k) as usize;
    if bpp == 0 || out.w == 0 || out.h == 0 {
        return dst;
    }
    for y in 0..out.h {
        let y0 = (y as u64 * src_h as u64 / out.h as u64) as u32;
        let y1 = ((y as u64 + 1) * src_h as u64 / out.h as u64).max(y0 as u64 + 1) as u32;
        for x in 0..out.w {
            let x0 = (x as u64 * src_w as u64 / out.w as u64) as u32;
            let x1 = ((x as u64 + 1) * src_w as u64 / out.w as u64).max(x0 as u64 + 1) as u32;
            let mut sb = 0u32;
            let mut sg = 0u32;
            let mut sr = 0u32;
            let mut n = 0u32;
            for yy in y0..y1.min(src_h) {
                let row = yy as usize * pitch as usize;
                for xx in x0..x1.min(src_w) {
                    let at = row + xx as usize * bpp;
                    if at + bpp > src.len() {
                        continue;
                    }
                    let (b, g, r) = pixel(k, &src[at..at + bpp]);
                    sb += b as u32;
                    sg += g as u32;
                    sr += r as u32;
                    n += 1;
                }
            }
            let o = (y as usize * out.w as usize + x as usize) * 3;
            if n != 0 {
                dst[o] = ((sb + n / 2) / n) as u8;
                dst[o + 1] = ((sg + n / 2) / n) as u8;
                dst[o + 2] = ((sr + n / 2) / n) as u8;
            }
        }
    }
    dst
}

pub fn base64(p: &[u8]) -> String {
    const K: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity((p.len() + 2) / 3 * 4);
    let mut i = 0usize;
    while i + 2 < p.len() {
        let v = ((p[i] as u32) << 16) | ((p[i + 1] as u32) << 8) | p[i + 2] as u32;
        s.push(K[(v >> 18) as usize] as char);
        s.push(K[((v >> 12) & 63) as usize] as char);
        s.push(K[((v >> 6) & 63) as usize] as char);
        s.push(K[(v & 63) as usize] as char);
        i += 3;
    }
    if i + 1 == p.len() {
        let v = (p[i] as u32) << 16;
        s.push(K[(v >> 18) as usize] as char);
        s.push(K[((v >> 12) & 63) as usize] as char);
        s.push('=');
        s.push('=');
    } else if i + 2 == p.len() {
        let v = ((p[i] as u32) << 16) | ((p[i + 1] as u32) << 8);
        s.push(K[(v >> 18) as usize] as char);
        s.push(K[((v >> 12) & 63) as usize] as char);
        s.push(K[((v >> 6) & 63) as usize] as char);
        s.push('=');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_quality_and_kinds() {
        let s = size_for(3840, 2160, 1280);
        assert!(s.w == 1280 && s.h == 720);
        let s = size_for(1280, 720, 1920);
        assert!(s.w == 1280 && s.h == 720);
        let s = size_for(2560, 1080, 0);
        assert!(s.w == K_DEFAULT_WIDTH && s.h == 540);
        assert_eq!(size_for(1920, 1080, 5).w, K_MIN_WIDTH);
        assert_eq!(size_for(0, 1080, 1280).w, 0);
        assert!(quality_of(0.5) == 0.5 && quality_of(0.0) == 0.92 && quality_of(3.0) == 0.92);
        assert_eq!(kind_of(crate::frame_format::FMT_B8G8R8A8_UNORM, crate::frame_format::CS_UNKNOWN), Kind::Bgra8);
        assert_eq!(kind_of(crate::frame_format::FMT_R10G10B10A2_UNORM, crate::frame_format::CS_SRGB), Kind::Rgb10);
        assert_eq!(kind_of(crate::frame_format::FMT_R10G10B10A2_UNORM, crate::frame_format::CS_HDR10), Kind::None);
        assert_eq!(kind_of(crate::frame_format::FMT_R16G16B16A16_FLOAT, crate::frame_format::CS_SCRGB), Kind::Half);
        assert_eq!(kind_of(2, crate::frame_format::CS_UNKNOWN), Kind::None);
    }

    #[test]
    fn pixels_halves_and_srgb() {
        let bgra = [10u8, 20, 30, 255];
        assert_eq!(pixel(Kind::Bgra8, &bgra), (10, 20, 30));
        assert_eq!(pixel(Kind::Rgba8, &bgra), (30, 20, 10));
        let ten = 1023u32 | (512u32 << 10) | (0u32 << 20);
        assert_eq!(pixel(Kind::Rgb10, &ten.to_le_bytes()), (0, 128, 255));
        assert!(half(0x3C00) == 1.0 && half(0x4000) == 2.0 && half(0x0000) == 0.0 && half(0xBC00) == -1.0);
        let white = [0x00u8, 0x41, 0x00, 0x41, 0x00, 0x41, 0x00, 0x3C];
        assert_eq!(pixel(Kind::Half, &white), (255, 255, 255));
        let black = [0u8, 0, 0, 0, 0x00, 0x7C, 0x00, 0x3C];
        assert_eq!(pixel(Kind::Half, &black), (255, 0, 0));
        assert!(srgb(0.5) == 188 && srgb(-1.0) == 0 && srgb(2.0) == 255);
    }

    #[test]
    fn shrink_and_base64() {
        let mut frame = [0u8; 2 * 32];
        let mut put = |x: usize, y: usize, v: u8| {
            let p = y * 32 + x * 4;
            frame[p] = v;
            frame[p + 1] = v;
            frame[p + 2] = v;
            frame[p + 3] = 255;
        };
        put(0, 0, 0);
        put(1, 0, 100);
        put(0, 1, 100);
        put(1, 1, 200);
        put(2, 0, 255);
        put(3, 0, 255);
        put(2, 1, 255);
        put(3, 1, 255);
        let out = shrink(Kind::Bgra8, &frame, 32, 4, 2, Size { w: 2, h: 1 });
        assert!(out.len() == 6 && out[0] == 100 && out[1] == 100 && out[2] == 100 && out[3] == 255 && out[5] == 255);
        let same = shrink(Kind::Bgra8, &frame, 32, 4, 2, Size { w: 4, h: 2 });
        assert!(same[3] == 100 && same[12] == 100 && same[15] == 200);
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}
