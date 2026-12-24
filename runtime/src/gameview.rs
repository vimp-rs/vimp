pub const K_MAGIC: u32 = 0x3256_4756;
pub const K_WIDTH: u32 = 1280;
pub const K_HEIGHT: u32 = 720;
pub const K_HEADER: usize = 64;
pub const K_BYTES: usize = K_HEADER + K_WIDTH as usize * K_HEIGHT as usize * 4;

pub fn fit(w: u32, h: u32) -> crate::shot::Size {
    let size = crate::shot::size_for(w, h, K_WIDTH);
    if size.h <= K_HEIGHT {
        return size;
    }
    crate::shot::Size {
        w: ((w as u64 * K_HEIGHT as u64 + h as u64 / 2) / h as u64).max(1) as u32,
        h: K_HEIGHT,
    }
}

pub fn copy_filtered(dst: &mut [u8], src: &[u8], pitch: u32, size: crate::shot::Size) {
    let row = size.w as usize * 4;
    if pitch as usize == row {
        let n = (row * size.h as usize).min(dst.len()).min(src.len());
        dst[..n].copy_from_slice(&src[..n]);
    } else {
        for y in 0..size.h as usize {
            let s = y * pitch as usize;
            let d = y * row;
            if d + row > dst.len() || s + row > src.len() {
                break;
            }
            dst[d..d + row].copy_from_slice(&src[s..s + row]);
        }
    }
}

pub fn rgba(dst: &mut [u8], out: crate::shot::Size, src: &[u8], pitch: u32, w: u32, h: u32, kind: crate::shot::Kind) {
    let bpp = crate::shot::bytes_per_pixel(kind) as usize;
    if w != out.w || h != out.h {
        let bgr = crate::shot::shrink(kind, src, pitch, w, h, out);
        let mut d = 0usize;
        let mut i = 0usize;
        while i + 2 < bgr.len() && d + 3 < dst.len() {
            dst[d] = bgr[i + 2];
            dst[d + 1] = bgr[i + 1];
            dst[d + 2] = bgr[i];
            dst[d + 3] = 255;
            i += 3;
            d += 4;
        }
        return;
    }
    let mut d = 0usize;
    for y in 0..out.h as usize {
        let row = y * pitch as usize;
        for x in 0..out.w as usize {
            if d + 3 >= dst.len() {
                return;
            }
            let at = row + x * bpp;
            let (b, g, r) = if bpp != 0 && at + bpp <= src.len() {
                crate::shot::pixel(kind, &src[at..at + bpp])
            } else {
                (0, 0, 0)
            };
            dst[d] = r;
            dst[d + 1] = g;
            dst[d + 2] = b;
            dst[d + 3] = 255;
            d += 4;
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pacer {
    pub until: i64,
    pub next: i64,
    pub last: i64,
    pub last_rate: i32,
    pub pending: i32,
}

pub const TICKS_PER_SEC: i64 = 10_000_000;
pub const TICKS_PER_MS: i64 = 10_000;

impl Pacer {
    pub fn due(&mut self, now: i64, demand: i32) -> bool {
        if now >= self.until {
            self.pending = 0;
        }
        if demand > 0 {
            let requested = if demand == 1 { 30 } else { (demand - 1).min(30) };
            self.pending = self.pending.max(requested);
            self.until = now + 80 * TICKS_PER_MS;
        }
        if self.pending == 0 {
            return false;
        }
        let step = TICKS_PER_SEC / self.pending as i64;
        let deadline = if self.last_rate == 0 {
            now
        } else if self.pending == self.last_rate {
            self.next
        } else {
            self.last + step
        };
        if now < deadline {
            return false;
        }
        self.next = if deadline + step <= now { now } else { deadline } + step;
        self.last = now;
        self.last_rate = self.pending;
        self.pending = 0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shot::Kind;

    #[test]
    fn fit_rgba_and_copy_filtered() {
        let wide = fit(3840, 2160);
        let tall = fit(1080, 1920);
        let small = fit(3, 5);
        assert!(wide.w == 1280 && wide.h == 720 && tall.w == 405 && tall.h == 720);
        assert!(small.w == 3 && small.h == 5);
        let rows: [u8; 24] = [0, 0, 0, 0, 1, 2, 3, 4, 0, 0, 0, 0, 0, 0, 0, 0, 5, 6, 7, 8, 0, 0, 0, 0];
        let mut live = [0u8; 8];
        rgba(&mut live, crate::shot::Size { w: 1, h: 2 }, &rows, 12, 2, 2, Kind::Bgra8);
        assert_eq!(live, [2, 1, 1, 255, 4, 3, 3, 255]);
        rgba(&mut live, crate::shot::Size { w: 1, h: 2 }, &rows[4..], 12, 1, 2, Kind::Rgba8);
        assert!(live[0] == 1 && live[4] == 5 && live[7] == 255);
        let gpu = [7u8, 8, 9, 255, 0, 0, 0, 0, 4, 5, 6, 255];
        let packed = [7u8, 8, 9, 255, 4, 5, 6, 255];
        copy_filtered(&mut live, &gpu, 8, crate::shot::Size { w: 1, h: 2 });
        assert_eq!(live, packed);
        copy_filtered(&mut live, &packed, 4, crate::shot::Size { w: 1, h: 2 });
        assert_eq!(live, packed);
    }

    #[test]
    fn pacer_paces_without_drift() {
        let mut pacer = Pacer::default();
        let start = 0i64;
        let due = |p: &mut Pacer, ms: i64, hz: i32| p.due(start + ms * TICKS_PER_MS, if hz != 0 { hz + 1 } else { 0 });
        assert!(!due(&mut pacer, 0, 0));
        assert!(due(&mut pacer, 1, 5));
        assert!(!due(&mut pacer, 50, 5));
        assert!(!due(&mut pacer, 190, 5));
        assert!(due(&mut pacer, 201, 5));
        assert!(!due(&mut pacer, 210, 30));
        assert!(due(&mut pacer, 235, 0));
        assert!(!due(&mut pacer, 450, 0));
        let mut uneven = Pacer::default();
        let mut captured = 0;
        for tick in 0..750i64 {
            let now = (tick * 1_000_000 / 75) * 10;
            if uneven.due(now, 31) {
                captured += 1;
            }
        }
        assert_eq!(captured, 300);
        assert!(!uneven.due(11 * TICKS_PER_SEC, 0));
        assert!(uneven.due(11 * TICKS_PER_SEC, 2));
        assert!(!uneven.due(11100 * TICKS_PER_MS, 2));
    }
}
