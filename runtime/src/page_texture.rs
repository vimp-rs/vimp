use crate::nui_surface::Rect;

pub const K_MIN_SIDE: u32 = 16;
pub const K_MAX_SIDE: u32 = 4096;
pub const K_SLOTS: usize = 4;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ask {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub tw: u32,
    pub th: u32,
}

pub fn valid(a: &Ask) -> bool {
    let inside = |v: f32| v.is_finite() && v >= 0.0 && v <= 1.0;
    inside(a.x)
        && inside(a.y)
        && inside(a.w)
        && inside(a.h)
        && a.w > 0.0
        && a.h > 0.0
        && a.x + a.w <= 1.0001
        && a.y + a.h <= 1.0001
        && a.tw >= K_MIN_SIDE
        && a.tw <= K_MAX_SIDE
        && a.th >= K_MIN_SIDE
        && a.th <= K_MAX_SIDE
}

fn at(f: f32, n: u32) -> i32 {
    let v = (f * n as f32).round() as i64;
    v.clamp(0, n as i64) as i32
}

pub fn pixels(a: &Ask, w: u32, h: u32) -> Rect {
    Rect {
        left: at(a.x, w),
        top: at(a.y, h),
        right: at(a.x + a.w, w),
        bottom: at(a.y + a.h, h),
    }
}

pub fn cross(a: Rect, b: Rect) -> Rect {
    Rect {
        left: a.left.max(b.left),
        top: a.top.max(b.top),
        right: a.right.min(b.right),
        bottom: a.bottom.min(b.bottom),
    }
}

pub fn punch(dst: &mut [u8], pitch: usize, area: Rect, hole: Rect) {
    let c = cross(area, hole);
    if c.empty() {
        return;
    }
    for y in c.top..c.bottom {
        let row = (y - area.top) as usize * pitch;
        let left = (c.left - area.left) as usize * 4;
        let right = (c.right - area.left) as usize * 4;
        if row + right <= dst.len() {
            dst[row + left..row + right].fill(0);
        }
    }
}

fn sample_pos(i: u32, n: u32, from: u32) -> u32 {
    let v = ((i as i64 * 2 + 1) * from as i64 * 256 / (2 * n as i64)) - 128;
    v.clamp(0, (from as i64 - 1) * 256) as u32
}

pub fn scale(page: &[u8], stride: usize, src: Rect, out: &mut [u32], tw: u32, th: u32) {
    let sw = (src.right - src.left) as u32;
    let sh = (src.bottom - src.top) as u32;
    if sw == 0 || sh == 0 {
        return;
    }
    let row_offset = |y: u32| (src.top as usize + y as usize) * stride + src.left as usize * 4;
    if sw == tw && sh == th {
        for y in 0..th {
            let base = row_offset(y);
            for x in 0..tw {
                let at = base + x as usize * 4;
                let v = u32::from_le_bytes([page[at], page[at + 1], page[at + 2], page[at + 3]]);
                out[(y * tw + x) as usize] = v | 0xFF00_0000;
            }
        }
        return;
    }
    for y in 0..th {
        let fy = sample_pos(y, th, sh);
        let y0 = fy >> 8;
        let wy = fy & 255;
        let a_base = row_offset(y0);
        let b_base = row_offset((y0 + 1).min(sh - 1));
        for x in 0..tw {
            let fx = sample_pos(x, tw, sw);
            let x0 = fx >> 8;
            let wx = fx & 255;
            let x1 = (x0 + 1).min(sw - 1);
            let read = |base: usize, px: u32| -> u32 {
                let at = base + px as usize * 4;
                u32::from_le_bytes([page[at], page[at + 1], page[at + 2], page[at + 3]])
            };
            let pa0 = read(a_base, x0);
            let pa1 = read(a_base, x1);
            let pb0 = read(b_base, x0);
            let pb1 = read(b_base, x1);
            let mut v = 0xFF00_0000u32;
            for c in (0..24).step_by(8) {
                let t = ((pa0 >> c) & 255) * (256 - wx) + ((pa1 >> c) & 255) * wx;
                let u = ((pb0 >> c) & 255) * (256 - wx) + ((pb1 >> c) & 255) * wx;
                v |= ((t * (256 - wy) + u * wy) >> 16) << c;
            }
            out[(y * tw + x) as usize] = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ask_pixels_and_holes() {
        const W: u32 = 320;
        const H: u32 = 200;
        let mut a = Ask {
            x: 0.25,
            y: 0.1,
            w: 0.5,
            h: 0.8,
            tw: 90,
            th: 160,
        };
        let r = pixels(&a, W, H);
        assert!(r.left == 80 && r.top == 20 && r.right == 240 && r.bottom == 180);
        assert!(valid(&a));
        a.w = 0.9;
        assert!(!valid(&a));
        a.w = 0.5;
        a.tw = 5000;
        assert!(!valid(&a));
        a.tw = 90;
        a.x = f32::NAN;
        assert!(!valid(&a));

        let mut page = vec![0xFFu8; 400];
        punch(&mut page, 40, Rect { left: 0, top: 0, right: 10, bottom: 10 }, Rect { left: 2, top: 3, right: 5, bottom: 12 });
        let cleared = page.chunks(4).filter(|c| c == &[0, 0, 0, 0]).count();
        assert_eq!(cleared, 3 * 7);
        assert_eq!(&page[(3 * 10 + 2) * 4..(3 * 10 + 2) * 4 + 4], &[0, 0, 0, 0]);
        assert_ne!(page[(3 * 10 + 5) * 4], 0);
        assert_ne!(page[(2 * 10 + 2) * 4], 0);
    }

    #[test]
    fn scale_keeps_flat_colour_opaque() {
        let src: Vec<u8> = (0..16 * 16)
            .flat_map(|_| 0x8040_2010u32.to_le_bytes())
            .collect();
        let mut out = vec![0u32; 8 * 24];
        scale(&src, 64, Rect { left: 0, top: 0, right: 16, bottom: 16 }, &mut out, 8, 24);
        assert!(out.iter().all(|&v| v == 0xFF40_2010));
        let mut same = vec![0u32; 16 * 16];
        scale(&src, 64, Rect { left: 0, top: 0, right: 16, bottom: 16 }, &mut same, 16, 16);
        assert!(same.iter().all(|&v| v == 0xFF40_2010));
    }
}
