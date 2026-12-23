use crate::frame_format::{
    CS_HDR10, FMT_B8G8R8A8_UNORM, FMT_R10G10B10A2_UNORM, FMT_R16G16B16A16_FLOAT, FMT_R8G8B8A8_UNORM,
};
use crate::nui_surface::Rect;

pub const PITCH_ALIGN: u32 = 256;
pub const PLACEMENT_ALIGN: u32 = 512;

pub fn align_up(v: u64, a: u64) -> u64 {
    if a == 0 {
        v
    } else {
        (v + a - 1) / a * a
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Upload {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub row_bytes: u32,
    pub pitch: u32,
    pub bytes: u64,
    pub src_offset: u64,
}

impl Upload {
    pub fn empty(&self) -> bool {
        self.w == 0 || self.h == 0
    }
}

pub fn upload_for(r: &Rect, stride: u32) -> Upload {
    let mut u = Upload::default();
    if r.empty() || r.left < 0 || r.top < 0 {
        return u;
    }
    u.x = r.left as u32;
    u.y = r.top as u32;
    u.w = (r.right - r.left) as u32;
    u.h = (r.bottom - r.top) as u32;
    u.row_bytes = u.w * 4;
    u.pitch = align_up(u64::from(u.row_bytes), u64::from(PITCH_ALIGN)) as u32;
    u.bytes = u64::from(u.pitch) * u64::from(u.h - 1) + u64::from(u.row_bytes);
    u.src_offset = u64::from(u.y) * u64::from(stride) + u64::from(u.x) * 4;
    u
}

pub fn copy_rows(slot: &[u8], stride: u32, dst: &mut [u8], u: &Upload) {
    if u.empty() {
        return;
    }
    let row = u.row_bytes as usize;
    let pitch = u.pitch as usize;
    let stride = stride as usize;
    let base = u.src_offset as usize;
    for y in 0..u.h as usize {
        let src_start = base + y * stride;
        let dst_start = y * pitch;
        if src_start + row <= slot.len() && dst_start + row <= dst.len() {
            dst[dst_start..dst_start + row].copy_from_slice(&slot[src_start..src_start + row]);
        }
    }
}

pub fn premultiply(bgra: u32) -> u32 {
    let a = bgra >> 24;
    let ch = |shift: u32| ((((bgra >> shift) & 0xFF) * a + 127) / 255) << shift;
    (a << 24) | ch(16) | ch(8) | ch(0)
}

pub fn over(dst: u32, src: u32) -> u32 {
    let inv = 255 - (src >> 24);
    let mut out = 0u32;
    for shift in (0..32).step_by(8) {
        let v = ((src >> shift) & 0xFF) + (((dst >> shift) & 0xFF) * inv + 127) / 255;
        out |= v.min(255) << shift;
    }
    out
}

pub fn premultiplied_ok(bgra: u32) -> bool {
    let a = bgra >> 24;
    ((bgra >> 16) & 0xFF) <= a && ((bgra >> 8) & 0xFF) <= a && (bgra & 0xFF) <= a
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

pub fn clip(x: f32, y: f32, w: f32, h: f32, tw: f32, th: f32) -> Quad {
    let tw = tw.max(1.0);
    let th = th.max(1.0);
    Quad {
        x0: x / tw * 2.0 - 1.0,
        y0: 1.0 - y / th * 2.0,
        x1: (x + w) / tw * 2.0 - 1.0,
        y1: 1.0 - (y + h) / th * 2.0,
    }
}

pub fn full() -> Quad {
    Quad {
        x0: -1.0,
        y0: 1.0,
        x1: 1.0,
        y1: -1.0,
    }
}

pub fn cursor_quad(cx: i32, cy: i32, cw: i32, ch: i32, bw: u32, bh: u32, size: i32) -> Quad {
    let sx = bw as f32 / cw.max(1) as f32;
    let sy = bh as f32 / ch.max(1) as f32;
    clip(
        cx as f32 * sx,
        cy as f32 * sy,
        size as f32 * sx,
        size as f32 * sy,
        bw as f32,
        bh as f32,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Unsupported,
    Sdr,
    Linear,
    Hdr10,
}

pub fn target_of(format: u32, color_space: u32) -> Target {
    match format {
        FMT_B8G8R8A8_UNORM | FMT_R8G8B8A8_UNORM => Target::Sdr,
        FMT_R10G10B10A2_UNORM => {
            if color_space == CS_HDR10 {
                Target::Hdr10
            } else {
                Target::Sdr
            }
        }
        FMT_R16G16B16A16_FLOAT => Target::Linear,
        _ => Target::Unsupported,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Candidate {
    pub queue: usize,
    pub device: usize,
    pub seen: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    None,
    InSwapChain,
    ThisThread,
    OnlyOne,
}

pub const RECENT_MS: u64 = 1000;
pub const INTERFACE_SLACK: usize = 0x80;

pub fn pick_queue(
    candidates: &[Candidate],
    device: usize,
    words: &[usize],
    thread_last: &Candidate,
    now: u64,
    out: &mut usize,
) -> Found {
    *out = 0;
    for c in candidates {
        if c.queue == 0 || c.device != device {
            continue;
        }
        for &word in words {
            if word >= c.queue && word <= c.queue + INTERFACE_SLACK {
                *out = c.queue;
                return Found::InSwapChain;
            }
        }
    }
    if thread_last.queue != 0
        && thread_last.device == device
        && now.saturating_sub(thread_last.seen) <= RECENT_MS
    {
        *out = thread_last.queue;
        return Found::ThisThread;
    }
    let mut only = 0usize;
    let mut count = 0usize;
    for c in candidates {
        if c.queue != 0 && c.device == device && now.saturating_sub(c.seen) <= RECENT_MS {
            only = c.queue;
            count += 1;
        }
    }
    if count == 1 {
        *out = only;
        return Found::OnlyOne;
    }
    Found::None
}

pub fn found_name(f: Found) -> &'static str {
    match f {
        Found::InSwapChain => "the one the swap chain holds",
        Found::ThisThread => "the last one the presenting thread used",
        Found::OnlyOne => "the only one of that device",
        Found::None => "none",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Draw {
    #[default]
    Frame,
    Overlay,
    Window,
}

pub fn draw_name(d: Draw) -> &'static str {
    match d {
        Draw::Frame => "frame",
        Draw::Overlay => "overlay",
        Draw::Window => "window",
    }
}

pub fn initial_mode(want_frame: bool, trial_mark: bool, why: &mut String) -> Draw {
    if !want_frame {
        *why = "the overlay was asked for".to_string();
        return Draw::Overlay;
    }
    if trial_mark {
        *why = "the last session that tried drawing in the game's frame never confirmed it".to_string();
        return Draw::Overlay;
    }
    why.clear();
    Draw::Frame
}

pub fn wait_done<Done, Wait, Now>(ms: u32, mut done: Done, mut wait: Wait, mut now: Now) -> bool
where
    Done: FnMut() -> bool,
    Wait: FnMut(u32),
    Now: FnMut() -> u64,
{
    let start = now();
    while !done() {
        let spent = now().saturating_sub(start);
        if spent >= u64::from(ms) {
            return false;
        }
        wait((u64::from(ms) - spent) as u32);
    }
    true
}

pub const CONFIRM_DRAWS: u32 = 600;
pub const NOT_READY_MS: u64 = 5000;

#[derive(Debug, Clone, Default)]
pub struct Fallback {
    pub mode: Draw,
    pub want_since: u64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct FallbackIn {
    pub now: u64,
    pub want: bool,
    pub last_ready: u64,
    pub frame_failed: bool,
    pub overlay_failed: bool,
}

impl Fallback {
    pub fn new() -> Self {
        Fallback {
            mode: Draw::Frame,
            want_since: 0,
        }
    }

    pub fn step(&mut self, input: &FallbackIn, why: &mut String) -> bool {
        if self.mode == Draw::Frame {
            if input.frame_failed {
                self.mode = Draw::Overlay;
                return true;
            }
            if !input.want {
                self.want_since = 0;
                return false;
            }
            if self.want_since == 0 {
                self.want_since = input.now;
            }
            let since = self.want_since.max(input.last_ready);
            if input.now > since && input.now - since > NOT_READY_MS {
                *why = if input.last_ready != 0 {
                    "the game stopped presenting frames we can draw on".to_string()
                } else {
                    "no frame of the game to draw on in 5 s".to_string()
                };
                self.mode = Draw::Overlay;
                return true;
            }
            return false;
        }
        if self.mode == Draw::Overlay && input.overlay_failed {
            self.mode = Draw::Window;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nui_surface::{clamp_dirty, draw_arrow};
    use std::cell::Cell;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn upload_rectangles_align_pitch_and_skip_empty() {
        let u = upload_for(&rect(10, 20, 110, 25), 1920 * 4);
        assert_eq!((u.x, u.y, u.w, u.h), (10, 20, 100, 5));
        assert_eq!((u.row_bytes, u.pitch), (400, 512));
        assert_eq!(u.bytes, 512 * 4 + 400);
        assert_eq!(u.src_offset, 20 * 1920 * 4 + 10 * 4);
        let whole = upload_for(&rect(0, 0, 1920, 1080), 1920 * 4);
        assert_eq!(whole.pitch, 7680);
        assert_eq!(whole.bytes, 7680u64 * 1080);
        let odd = upload_for(&rect(0, 0, 1366, 1), 1366 * 4);
        assert_eq!(odd.pitch, 5632);
        assert_eq!(odd.bytes, 5464);
        assert!(upload_for(&rect(5, 5, 5, 9), 64).empty());
        assert!(upload_for(&Rect::default(), 64).empty());
        assert_eq!(align_up(0, 512), 0);
        assert_eq!(align_up(1, 512), 512);
        assert_eq!(align_up(512, 512), 512);
        assert_eq!(align_up(513, 512), 1024);
    }

    #[test]
    fn wait_done_tolerates_stale_signals_and_spends_its_time() {
        fn call(
            clock: &Cell<u64>,
            finished: &Cell<u64>,
            waits: &Cell<i32>,
            stale: &Cell<bool>,
            ms: u32,
        ) -> bool {
            wait_done(
                ms,
                || clock.get() >= finished.get(),
                |left| {
                    waits.set(waits.get() + 1);
                    if stale.get() {
                        stale.set(false);
                    } else {
                        clock.set((clock.get() + u64::from(left)).min(finished.get()));
                    }
                },
                || clock.get(),
            )
        }

        let clock = Cell::new(1000u64);
        let finished = Cell::new(1008u64);
        let waits = Cell::new(0i32);
        let stale = Cell::new(true);
        assert!(call(&clock, &finished, &waits, &stale, 100));
        assert_eq!(waits.get(), 2);
        assert!(call(&clock, &finished, &waits, &stale, 100));
        assert_eq!(waits.get(), 2);
        finished.set(5000);
        assert!(!call(&clock, &finished, &waits, &stale, 100));
        assert_eq!(clock.get(), 1108);
        assert!(!call(&clock, &finished, &waits, &stale, 0));
        assert_eq!(waits.get(), 3);
    }

    #[test]
    fn copy_rows_moves_only_the_rectangle_at_its_pitch() {
        let w = 70usize;
        let h = 9usize;
        let stride = 280u32;
        let slot: Vec<u8> = (0..(stride as usize * h))
            .map(|i| (i * 7 + 3) as u8)
            .collect();
        let c = upload_for(&clamp_dirty(rect(3, 2, 68, 7), w as u32, h as u32), stride);
        let mut up = vec![0xEEu8; c.bytes as usize];
        copy_rows(&slot, stride, &mut up, &c);
        let mut same = true;
        for y in 0..c.h as usize {
            let a = &up[y * c.pitch as usize..y * c.pitch as usize + c.row_bytes as usize];
            let b = &slot[(2 + y) * stride as usize + 3 * 4..(2 + y) * stride as usize + 3 * 4 + c.row_bytes as usize];
            same &= a == b;
        }
        assert!(same);
        assert_eq!(c.pitch, 512);
        assert_eq!(up[c.row_bytes as usize], 0xEE);
        let b = upload_for(
            &clamp_dirty(rect(-50, 3, 9999, 2), w as u32, h as u32),
            stride,
        );
        assert_eq!((b.x, b.y, b.w, b.h), (0, 0, w as u32, h as u32));
        let b2 = upload_for(
            &clamp_dirty(rect(60, 0, 9999, 9999), w as u32, h as u32),
            stride,
        );
        assert_eq!((b2.x, b2.w, b2.h), (60, 10, h as u32));
        assert!(b2.src_offset + (b2.h as u64 - 1) * u64::from(stride) + u64::from(b2.row_bytes) <= slot.len() as u64);
    }

    #[test]
    fn premultiplied_blend_and_arrow_pixels_are_valid() {
        assert_eq!(premultiply(0x80FF_0000), 0x8080_0000);
        assert_eq!(premultiply(0xFF12_3456), 0xFF12_3456);
        assert_eq!(premultiply(0x00FF_FFFF), 0);
        assert!(premultiplied_ok(0x8080_0000));
        assert!(!premultiplied_ok(0x80FF_0000));
        assert_eq!(over(0xFF00_FF00, 0x0000_0000), 0xFF00_FF00);
        assert_eq!(over(0xFF00_FF00, 0xFFFF_0000), 0xFFFF_0000);
        let mixed = over(0xFF00_00FF, premultiply(0x80FF_0000));
        assert_eq!((mixed >> 16) & 0xFF, 0x80);
        assert_eq!(mixed & 0xFF, 0x7F);
        assert_eq!(mixed >> 24, 0xFF);
        let mut ar = vec![0u32; 32 * 32];
        draw_arrow(&mut ar, 32, 32);
        assert!(ar.iter().all(|&v| premultiplied_ok(v)));
    }

    #[test]
    fn quads_map_pixels_to_clip_space() {
        let f = full();
        assert_eq!((f.x0, f.y0, f.x1, f.y1), (-1.0, 1.0, 1.0, -1.0));
        let q = clip(0.0, 0.0, 960.0, 540.0, 1920.0, 1080.0);
        assert_eq!((q.x0, q.y0, q.x1, q.y1), (-1.0, 1.0, 0.0, 0.0));
        let cq = cursor_quad(960, 540, 1920, 1080, 3840, 2160, 32);
        assert!((cq.x0 - 0.0).abs() < 1e-6);
        assert!((cq.y0 - 0.0).abs() < 1e-6);
        assert!((cq.x1 - 64.0 / 3840.0 * 2.0).abs() < 1e-6);
        let cz = cursor_quad(0, 0, 0, 0, 0, 0, 32);
        assert!(cz.x0.is_finite() && cz.y1.is_finite());
    }

    #[test]
    fn target_formats_and_queue_selection_match_the_game() {
        assert_eq!(target_of(FMT_B8G8R8A8_UNORM, crate::frame_format::CS_UNKNOWN), Target::Sdr);
        assert_eq!(target_of(FMT_R8G8B8A8_UNORM, crate::frame_format::CS_SRGB), Target::Sdr);
        assert_eq!(target_of(FMT_R10G10B10A2_UNORM, crate::frame_format::CS_UNKNOWN), Target::Sdr);
        assert_eq!(target_of(FMT_R10G10B10A2_UNORM, CS_HDR10), Target::Hdr10);
        assert_eq!(target_of(FMT_R16G16B16A16_FLOAT, crate::frame_format::CS_SCRGB), Target::Linear);
        assert_eq!(target_of(2, crate::frame_format::CS_UNKNOWN), Target::Unsupported);
        assert_eq!(target_of(91, 0), Target::Unsupported);

        let dev_a = 0xA000usize;
        let dev_b = 0xB000usize;
        let cs = [
            Candidate {
                queue: 0x1000,
                device: dev_a,
                seen: 8000,
            },
            Candidate {
                queue: 0x2000,
                device: dev_a,
                seen: 9900,
            },
            Candidate {
                queue: 0x3000,
                device: dev_b,
                seen: 9950,
            },
        ];
        let words = [0x55usize, 0x2008, 0x77, 0];
        let mut got = 0usize;
        assert_eq!(
            pick_queue(&cs, dev_a, &words, &Candidate::default(), 10000, &mut got),
            Found::InSwapChain
        );
        assert_eq!(got, 0x2000);
        let words2 = [0x3000usize, 0];
        assert_eq!(
            pick_queue(&cs, dev_a, &words2, &Candidate::default(), 10000, &mut got),
            Found::OnlyOne
        );
        assert_eq!(got, 0x2000);
        let last = Candidate {
            queue: 0x1000,
            device: dev_a,
            seen: 9990,
        };
        assert_eq!(
            pick_queue(&cs, dev_a, &words2, &last, 10000, &mut got),
            Found::ThisThread
        );
        assert_eq!(got, 0x1000);
        let stale = Candidate {
            queue: 0x1000,
            device: dev_a,
            seen: 5000,
        };
        assert_eq!(
            pick_queue(&cs, dev_a, &words2, &stale, 10000, &mut got),
            Found::OnlyOne
        );
        assert_eq!(got, 0x2000);
        let two = [
            Candidate {
                queue: 0x1000,
                device: dev_a,
                seen: 9900,
            },
            Candidate {
                queue: 0x2000,
                device: dev_a,
                seen: 9900,
            },
        ];
        assert_eq!(
            pick_queue(&two, dev_a, &[], &Candidate::default(), 10000, &mut got),
            Found::None
        );
        assert_eq!(got, 0);
        assert_eq!(
            pick_queue(&[], dev_a, &[], &Candidate::default(), 10000, &mut got),
            Found::None
        );
    }

    #[test]
    fn fallback_starts_in_the_frame_and_only_moves_down() {
        let mut why = String::new();
        assert_eq!(initial_mode(true, false, &mut why), Draw::Frame);
        assert!(why.is_empty());
        assert_eq!(initial_mode(false, false, &mut why), Draw::Overlay);
        assert_eq!(initial_mode(true, true, &mut why), Draw::Overlay);
        assert!(!why.is_empty());

        let mut fb = Fallback::new();
        let mut input = FallbackIn {
            now: 1000,
            ..FallbackIn::default()
        };
        assert!(!fb.step(&input, &mut why));
        assert_eq!(fb.mode, Draw::Frame);
        input.now = 100000;
        assert!(!fb.step(&input, &mut why));
        assert_eq!(fb.mode, Draw::Frame);
        input.want = true;
        input.now = 200000;
        assert!(!fb.step(&input, &mut why));
        input.now = 200000 + NOT_READY_MS;
        assert!(!fb.step(&input, &mut why));
        input.last_ready = 204000;
        input.now = 208000;
        assert!(!fb.step(&input, &mut why));
        assert_eq!(fb.mode, Draw::Frame);
        input.now = 204000 + NOT_READY_MS + 1;
        assert!(fb.step(&input, &mut why));
        assert_eq!(fb.mode, Draw::Overlay);
        assert!(why.contains("stopped"));

        let mut never = Fallback::new();
        let mut n2 = FallbackIn {
            want: true,
            now: 50,
            ..FallbackIn::default()
        };
        never.step(&n2, &mut why);
        n2.now = 50 + NOT_READY_MS + 1;
        assert!(never.step(&n2, &mut why));
        assert_eq!(never.mode, Draw::Overlay);
        assert!(why.contains("no frame"));

        let mut broke = Fallback::new();
        let mut n3 = FallbackIn::default();
        n3.frame_failed = true;
        why = "the game's swap chain is not Direct3D 12".to_string();
        assert!(broke.step(&n3, &mut why));
        assert_eq!(broke.mode, Draw::Overlay);
        assert_eq!(why, "the game's swap chain is not Direct3D 12");
        n3.frame_failed = false;
        assert!(!broke.step(&n3, &mut why));
        assert_eq!(broke.mode, Draw::Overlay);
        n3.overlay_failed = true;
        assert!(broke.step(&n3, &mut why));
        assert_eq!(broke.mode, Draw::Window);
        n3.overlay_failed = false;
        n3.frame_failed = true;
        assert!(!broke.step(&n3, &mut why));
        assert_eq!(broke.mode, Draw::Window);
    }

    #[test]
    fn names_are_stable() {
        assert_eq!(found_name(Found::InSwapChain), "the one the swap chain holds");
        assert_eq!(found_name(Found::ThisThread), "the last one the presenting thread used");
        assert_eq!(found_name(Found::OnlyOne), "the only one of that device");
        assert_eq!(found_name(Found::None), "none");
        assert_eq!(draw_name(Draw::Frame), "frame");
        assert_eq!(draw_name(Draw::Overlay), "overlay");
        assert_eq!(draw_name(Draw::Window), "window");
    }
}
