use std::sync::atomic::{AtomicU32, Ordering};

pub const WM_NCLBUTTONDOWN: u32 = 0x00A1;
pub const WM_NCLBUTTONDBLCLK: u32 = 0x00A3;
pub const WM_NCRBUTTONDOWN: u32 = 0x00A4;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KEYUP: u32 = 0x0101;
pub const WM_CHAR: u32 = 0x0102;
pub const WM_DEADCHAR: u32 = 0x0103;
pub const WM_SYSKEYDOWN: u32 = 0x0104;
pub const WM_SYSKEYUP: u32 = 0x0105;
pub const WM_SYSCHAR: u32 = 0x0106;
pub const WM_SYSDEADCHAR: u32 = 0x0107;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
pub const WM_RBUTTONDOWN: u32 = 0x0204;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_RBUTTONDBLCLK: u32 = 0x0206;
pub const WM_MBUTTONDOWN: u32 = 0x0207;
pub const WM_MBUTTONUP: u32 = 0x0208;
pub const WM_MBUTTONDBLCLK: u32 = 0x0209;
pub const WM_MOUSEWHEEL: u32 = 0x020A;
pub const WM_XBUTTONDOWN: u32 = 0x020B;
pub const WM_XBUTTONUP: u32 = 0x020C;
pub const WM_XBUTTONDBLCLK: u32 = 0x020D;
pub const WM_MOUSEHWHEEL: u32 = 0x020E;
pub const VK_F4: u32 = 0x73;
pub const MK_LBUTTON: usize = 0x0001;
pub const MK_RBUTTON: usize = 0x0002;
pub const XBUTTON1: u16 = 1;
pub const XBUTTON2: u16 = 2;

pub const SURFACE_MAGIC: u32 = 0x4955_4E56;
pub const SURFACE_VERSION: u32 = 1;
pub const HEADER_BYTES: usize = 4096;
pub const FRESH: u32 = 4;
pub const OFF_MAGIC: usize = 0;
pub const OFF_VERSION: usize = 4;
pub const OFF_WIDTH: usize = 8;
pub const OFF_HEIGHT: usize = 12;
pub const OFF_STRIDE: usize = 16;
pub const OFF_MIDDLE: usize = 20;
pub const OFF_PUBLISHED: usize = 24;
pub const OFF_DIRTY: usize = 32;
pub const OFF_FRAME_META: usize = 80;
pub const FRAME_META_BYTES: usize = 12;

pub fn surface_bytes(w: u32, h: u32) -> usize {
    HEADER_BYTES + 3usize * w as usize * 4 * h as usize
}

pub fn slot_offset(slot: u32, w: u32, h: u32) -> usize {
    HEADER_BYTES + slot as usize * w as usize * 4 * h as usize
}

pub fn take(middle: &AtomicU32, front: &mut u32) -> Option<u32> {
    if middle.load(Ordering::Acquire) & FRESH == 0 {
        return None;
    }
    *front = middle.swap(*front, Ordering::AcqRel) & 3;
    Some(*front)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }
}

pub fn clamp_dirty(mut r: Rect, w: u32, h: u32) -> Rect {
    let w = w as i32;
    let h = h as i32;
    r.left = r.left.clamp(0, w);
    r.right = r.right.clamp(0, w);
    r.top = r.top.clamp(0, h);
    r.bottom = r.bottom.clamp(0, h);
    if r.empty() {
        r = Rect {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
    }
    r
}

pub const INPUT_MAGIC: u32 = 0x4E49_4E56;
pub const IN_OFF_CAPACITY: usize = 8;
pub const IN_OFF_HEAD: usize = 64;
pub const IN_OFF_TAIL: usize = 128;
pub const IN_OFF_DROPPED: usize = 132;
pub const IN_OFF_EVENTS: usize = 256;
pub const EVENT_BYTES: usize = 16;

pub const EV_KEY_DOWN: u8 = 1;
pub const EV_KEY_UP: u8 = 2;
pub const EV_CHAR: u8 = 3;
pub const EV_MOVE: u8 = 4;
pub const EV_BUTTON_DOWN: u8 = 5;
pub const EV_BUTTON_UP: u8 = 6;
pub const EV_WHEEL: u8 = 7;

pub const MODS_ALT: u16 = 1;
pub const MODS_CTRL: u16 = 2;
pub const MODS_META: u16 = 4;
pub const MODS_SHIFT: u16 = 8;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Event {
    pub kind: u8,
    pub flags: u8,
    pub mods: u16,
    pub a: u32,
    pub x: i32,
    pub y: i32,
}

impl Event {
    pub fn to_bytes(&self) -> [u8; EVENT_BYTES] {
        let mut b = [0u8; EVENT_BYTES];
        b[0] = self.kind;
        b[1] = self.flags;
        b[2..4].copy_from_slice(&self.mods.to_ne_bytes());
        b[4..8].copy_from_slice(&self.a.to_ne_bytes());
        b[8..12].copy_from_slice(&self.x.to_ne_bytes());
        b[12..16].copy_from_slice(&self.y.to_ne_bytes());
        b
    }

    pub fn from_bytes(b: &[u8; EVENT_BYTES]) -> Event {
        Event {
            kind: b[0],
            flags: b[1],
            mods: u16::from_ne_bytes([b[2], b[3]]),
            a: u32::from_ne_bytes([b[4], b[5], b[6], b[7]]),
            x: i32::from_ne_bytes([b[8], b[9], b[10], b[11]]),
            y: i32::from_ne_bytes([b[12], b[13], b[14], b[15]]),
        }
    }
}

pub fn push(ring: &mut [u8], e: &Event) -> bool {
    if ring.len() < IN_OFF_EVENTS || (ring.as_ptr() as usize) % 4 != 0 {
        return false;
    }
    let base = ring.as_mut_ptr();
    let cap_atomic = unsafe { AtomicU32::from_ptr(base.add(IN_OFF_CAPACITY).cast::<u32>()) };
    let cap = cap_atomic.load(Ordering::Relaxed);
    if cap == 0 || (cap & (cap - 1)) != 0 {
        return false;
    }
    if ring.len() < IN_OFF_EVENTS + cap as usize * EVENT_BYTES {
        return false;
    }
    let head = unsafe { AtomicU32::from_ptr(base.add(IN_OFF_HEAD).cast::<u32>()) };
    let tail = unsafe { AtomicU32::from_ptr(base.add(IN_OFF_TAIL).cast::<u32>()) };
    let dropped = unsafe { AtomicU32::from_ptr(base.add(IN_OFF_DROPPED).cast::<u32>()) };
    let h = head.load(Ordering::Relaxed);
    if h.wrapping_sub(tail.load(Ordering::Acquire)) >= cap {
        dropped.fetch_add(1, Ordering::Relaxed);
        return false;
    }
    let slot = (h & (cap - 1)) as usize;
    let bytes = e.to_bytes();
    unsafe {
        std::ptr::copy_nonoverlapping(
            bytes.as_ptr(),
            base.add(IN_OFF_EVENTS + slot * EVENT_BYTES),
            EVENT_BYTES,
        );
    }
    head.store(h.wrapping_add(1), Ordering::Release);
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Focus {
    pub kb: bool,
    pub cursor: bool,
    pub keep: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Pass,
    Forward,
    Take,
    Drop,
}

pub fn is_key_msg(m: u32) -> bool {
    matches!(m, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP)
}

pub fn is_char_msg(m: u32) -> bool {
    matches!(m, WM_CHAR | WM_SYSCHAR | WM_DEADCHAR | WM_SYSDEADCHAR)
}

pub fn is_mouse_msg(m: u32) -> bool {
    (m >= WM_MOUSEMOVE && m <= WM_MBUTTONDBLCLK)
        || m == WM_MOUSEWHEEL
        || m == WM_MOUSEHWHEEL
        || (m >= WM_XBUTTONDOWN && m <= WM_XBUTTONDBLCLK)
}

#[derive(Debug, Clone, Copy, Default)]
pub struct FrameLoop {
    pub pressed: bool,
}

impl FrameLoop {
    pub fn owns(&mut self, m: u32, wp: usize, modal: bool) -> bool {
        if matches!(m, WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK | WM_NCRBUTTONDOWN) {
            self.pressed = true;
            return true;
        }
        if is_key_msg(m) || is_char_msg(m) {
            return modal;
        }
        if !is_mouse_msg(m) {
            return false;
        }
        let mine = self.pressed || modal;
        if m == WM_LBUTTONUP || m == WM_RBUTTONUP {
            self.pressed = false;
            return mine;
        }
        let down = m == WM_LBUTTONDOWN || m == WM_RBUTTONDOWN;
        if down || (m == WM_MOUSEMOVE && (wp & (MK_LBUTTON | MK_RBUTTON)) == 0) {
            self.pressed = false;
        }
        self.pressed || modal
    }
}

pub fn route(msg: u32, wp: usize, f: &Focus, held: bool) -> Route {
    if is_key_msg(msg) {
        let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        if !f.kb {
            return if up && held { Route::Forward } else { Route::Pass };
        }
        if msg == WM_SYSKEYDOWN && wp == VK_F4 as usize {
            return Route::Pass;
        }
        return Route::Take;
    }
    if is_char_msg(msg) {
        if !f.kb {
            return Route::Pass;
        }
        if msg != WM_CHAR {
            return Route::Drop;
        }
        return Route::Take;
    }
    if is_mouse_msg(msg) {
        return if f.cursor { Route::Take } else { Route::Pass };
    }
    Route::Pass
}

pub fn take_raw(mouse: bool, f: &Focus) -> bool {
    if mouse {
        f.cursor && !f.keep
    } else {
        f.kb && !f.keep
    }
}

pub fn consume_raw(mouse: bool, f: &Focus, filtered: bool) -> bool {
    take_raw(mouse, f) && !(mouse && filtered)
}

pub fn button_of(msg: u32, wp: usize) -> u8 {
    match msg {
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK => 0,
        WM_RBUTTONDOWN | WM_RBUTTONUP | WM_RBUTTONDBLCLK => 1,
        WM_MBUTTONDOWN | WM_MBUTTONUP | WM_MBUTTONDBLCLK => 2,
        _ => {
            if ((wp >> 16) & 0xFFFF) as u16 == XBUTTON2 {
                4
            } else {
                3
            }
        }
    }
}

pub fn is_button_down(m: u32) -> bool {
    matches!(
        m,
        WM_LBUTTONDOWN
            | WM_RBUTTONDOWN
            | WM_MBUTTONDOWN
            | WM_XBUTTONDOWN
            | WM_LBUTTONDBLCLK
            | WM_RBUTTONDBLCLK
            | WM_MBUTTONDBLCLK
            | WM_XBUTTONDBLCLK
    )
}

pub fn is_button_up(m: u32) -> bool {
    matches!(
        m,
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP
    )
}

pub fn key_bits(wp: usize, lp: usize) -> u32 {
    let lp = lp as u32;
    let scan = (lp >> 16) & 0xFF;
    let ext = (lp >> 24) & 1;
    let repeat = (lp >> 30) & 1;
    (wp as u32 & 0xFF) | (scan << 8) | (ext << 16) | (repeat << 17)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub relative: bool,
}

impl Default for Cursor {
    fn default() -> Self {
        Cursor {
            x: 0,
            y: 0,
            w: 1,
            h: 1,
            relative: false,
        }
    }
}

impl Cursor {
    pub fn size(&mut self, cw: i32, ch: i32) {
        self.w = cw.max(1);
        self.h = ch.max(1);
        self.x = self.x.clamp(0, self.w - 1);
        self.y = self.y.clamp(0, self.h - 1);
    }

    pub fn center(&mut self) {
        self.x = self.w / 2;
        self.y = self.h / 2;
    }

    pub fn absolute(&mut self, ax: i32, ay: i32) {
        if self.relative {
            return;
        }
        self.x = ax.clamp(0, self.w - 1);
        self.y = ay.clamp(0, self.h - 1);
    }

    pub fn step(&mut self, dx: i32, dy: i32) -> bool {
        if !self.relative || (dx == 0 && dy == 0) {
            return false;
        }
        self.x = (self.x + dx).clamp(0, self.w - 1);
        self.y = (self.y + dy).clamp(0, self.h - 1);
        true
    }

    pub fn place(&mut self, fx: f32, fy: f32) {
        let nx = (fx.clamp(0.0, 1.0) * self.w as f32) as i32;
        let ny = (fy.clamp(0.0, 1.0) * self.h as f32) as i32;
        self.x = nx.clamp(0, self.w - 1);
        self.y = ny.clamp(0, self.h - 1);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CursorMode {
    pub used_fallback: bool,
    pub pinned: bool,
    pub samples: i32,
    pub first: u64,
}

impl CursorMode {
    pub fn background(&mut self) {
        self.samples = 0;
        self.pinned = false;
    }

    pub fn raw(&mut self, c: &Cursor, now: u64, dx: i32, dy: i32) {
        if self.pinned || c.relative || (dx == 0 && dy == 0) {
            return;
        }
        if c.w < 64
            || c.h < 64
            || c.x < c.w / 2 - 2
            || c.x > c.w / 2 + 2
            || c.y < c.h / 2 - 2
            || c.y > c.h / 2 + 2
        {
            self.samples = 0;
            return;
        }
        if self.samples == 0 || now.saturating_sub(self.first) > 500 {
            self.first = now;
            self.samples = 0;
        }
        self.samples += 1;
        if self.samples >= 5 && now.saturating_sub(self.first) >= 100 {
            self.pinned = true;
        }
    }

    pub fn observe_pointer(&mut self, c: &Cursor, x: i32, y: i32) {
        if x < c.w / 2 - 2 || x > c.w / 2 + 2 || y < c.h / 2 - 2 || y > c.h / 2 + 2 {
            self.background();
        }
    }

    pub fn update(&mut self, c: &mut Cursor, mode: i32, visible: bool, first_focus: bool) -> bool {
        let relative = mode == 2 || (mode == 0 && (!visible || self.pinned));
        if first_focus && relative {
            c.center();
        }
        c.relative = relative;
        relative
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct WindowMotion {
    pub have: bool,
    pub x: i32,
    pub y: i32,
}

impl WindowMotion {
    pub fn move_by(&mut self, c: &mut Cursor, px: i32, py: i32, enabled: bool) -> bool {
        if !enabled || !c.relative {
            self.have = false;
            return false;
        }
        let previous = self.have;
        let dx = px - self.x;
        let dy = py - self.y;
        self.x = px;
        self.y = py;
        self.have = true;
        if !previous || (px == c.w / 2 && py == c.h / 2) {
            return false;
        }
        c.step(dx, dy)
    }
}

#[derive(Debug, Clone, Default)]
pub struct PageCursor {
    pub owner: String,
    pub saved: bool,
    pub fallback: bool,
    pub x: i32,
    pub y: i32,
}

impl PageCursor {
    pub fn release(&mut self, c: &Cursor, mode: &CursorMode, handed: bool) {
        self.saved = !self.owner.is_empty() && (c.relative || handed);
        self.x = c.x;
        self.y = c.y;
        self.fallback = mode.used_fallback;
    }

    pub fn acquire(&mut self, page: &str, c: &mut Cursor, mode: &mut CursorMode) -> bool {
        let resume = self.saved && page == self.owner;
        self.owner = page.to_string();
        self.saved = false;
        *mode = CursorMode::default();
        if resume {
            c.x = self.x.clamp(0, c.w - 1);
            c.y = self.y.clamp(0, c.h - 1);
            mode.used_fallback = self.fallback;
        }
        resume
    }
}

pub fn scale_point(p: (i32, i32), from_w: i32, from_h: i32, to_w: i32, to_h: i32) -> (i32, i32) {
    if from_w <= 0 || from_h <= 0 || to_w <= 0 || to_h <= 0 || (from_w == to_w && from_h == to_h) {
        return p;
    }
    let one = |v: i32, from: i32, to: i32| -> i32 {
        let r = v as f64 * to as f64 / from as f64;
        if r < 0.0 {
            (r - 0.5) as i32
        } else {
            (r + 0.5) as i32
        }
    };
    (one(p.0, from_w, to_w), one(p.1, from_h, to_h))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StepSource {
    pub raw_at: u64,
}

impl StepSource {
    pub const RAW_FRESH_MS: u64 = 500;

    pub fn raw(&mut self, now: u64) {
        self.raw_at = now;
    }

    pub fn hook_counts(&self, now: u64) -> bool {
        self.raw_at == 0 || now.saturating_sub(self.raw_at) >= Self::RAW_FRESH_MS
    }
}

pub const ARROW_W: usize = 12;
pub const ARROW_H: usize = 19;
pub const ARROW: [&str; ARROW_H] = [
    "#           ",
    "##          ",
    "#.#         ",
    "#..#        ",
    "#...#       ",
    "#....#      ",
    "#.....#     ",
    "#......#    ",
    "#.......#   ",
    "#........#  ",
    "#.........# ",
    "#......#####",
    "#...#..#    ",
    "#..# #..#   ",
    "#.#  #..#   ",
    "##    #..#  ",
    "#     #..#  ",
    "       ##   ",
    "            ",
];

pub fn draw_arrow(px: &mut [u32], w: usize, h: usize) {
    for y in 0..h {
        for x in 0..w {
            let c = if y < ARROW_H && x < ARROW_W {
                ARROW[y].as_bytes()[x]
            } else {
                b' '
            };
            px[y * w + x] = match c {
                b'#' => 0xFF00_0000,
                b'.' => 0xFFFF_FFFF,
                _ => 0,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Writer {
        back: u32,
        carried: Rect,
    }

    impl Writer {
        fn new() -> Self {
            Writer {
                back: 0,
                carried: Rect::default(),
            }
        }

        fn unite(a: Rect, b: Rect) -> Rect {
            if a.empty() {
                return b;
            }
            if b.empty() {
                return a;
            }
            Rect {
                left: a.left.min(b.left),
                top: a.top.min(b.top),
                right: a.right.max(b.right),
                bottom: a.bottom.max(b.bottom),
            }
        }

        fn publish(&mut self, middle: &AtomicU32, changed: Rect, dirty: &mut [Rect; 3]) {
            let pending = (middle.load(Ordering::Acquire) & FRESH) != 0;
            let r = if pending {
                Self::unite(self.carried, changed)
            } else {
                changed
            };
            dirty[self.back as usize] = r;
            let prev = middle.swap(self.back | FRESH, Ordering::AcqRel);
            self.carried = r;
            self.back = prev & 3;
        }
    }

    #[test]
    fn section_layout_is_three_slots_after_a_four_kilobyte_header() {
        assert_eq!(surface_bytes(1920, 1080), 4096 + 3 * 1920 * 1080 * 4);
        assert_eq!(slot_offset(2, 1280, 720), 4096 + 2 * 1280 * 720 * 4);
        assert_eq!(slot_offset(1, 7, 3) % 4, 0);
    }

    #[test]
    fn triple_buffer_takes_newest_slot_and_never_returns_the_writer_slot() {
        let middle = AtomicU32::new(1);
        let mut front = 2u32;
        let mut w = Writer::new();
        let mut dirty = [Rect::default(); 3];
        assert_eq!(take(&middle, &mut front), None);
        w.publish(
            &middle,
            Rect {
                left: 0,
                top: 0,
                right: 10,
                bottom: 10,
            },
            &mut dirty,
        );
        assert_eq!(take(&middle, &mut front), Some(0));
        assert_eq!(take(&middle, &mut front), None);
        w.publish(
            &middle,
            Rect {
                left: 100,
                top: 100,
                right: 110,
                bottom: 110,
            },
            &mut dirty,
        );
        w.publish(
            &middle,
            Rect {
                left: 200,
                top: 5,
                right: 201,
                bottom: 6,
            },
            &mut dirty,
        );
        let s2 = take(&middle, &mut front).unwrap();
        assert_ne!(s2, w.back);
        assert_eq!(
            dirty[s2 as usize],
            Rect {
                left: 100,
                top: 5,
                right: 201,
                bottom: 110
            }
        );
        let mut ok = true;
        for i in 0..100 {
            w.publish(
                &middle,
                Rect {
                    left: i,
                    top: i,
                    right: i + 1,
                    bottom: i + 1,
                },
                &mut dirty,
            );
            if i % 3 != 0 {
                let s = take(&middle, &mut front);
                let m = middle.load(Ordering::Acquire) & 3;
                ok &= s.is_some();
                if let Some(s) = s {
                    ok &= s != w.back && m != w.back && s != m;
                }
            }
        }
        assert!(ok);
    }

    #[test]
    fn clamp_dirty_bounds_rectangles_and_repairs_broken_ones() {
        let r = clamp_dirty(
            Rect {
                left: -5,
                top: 10,
                right: 5000,
                bottom: 20,
            },
            1920,
            1080,
        );
        assert_eq!(
            (r.left, r.top, r.right, r.bottom),
            (0, 10, 1920, 20)
        );
        let r = clamp_dirty(
            Rect {
                left: 50,
                top: 50,
                right: 10,
                bottom: 10,
            },
            640,
            480,
        );
        assert_eq!((r.left, r.right, r.bottom), (0, 640, 480));
    }

    #[test]
    fn input_ring_wraps_reports_drops_and_layout_matches_helper() {
        let mut ring = vec![0u8; IN_OFF_EVENTS + 4 * EVENT_BYTES];
        let cap = 4u32;
        ring[IN_OFF_CAPACITY..IN_OFF_CAPACITY + 4].copy_from_slice(&cap.to_ne_bytes());
        let start = 0xFFFF_FFFEu32;
        ring[IN_OFF_HEAD..IN_OFF_HEAD + 4].copy_from_slice(&start.to_ne_bytes());
        ring[IN_OFF_TAIL..IN_OFF_TAIL + 4].copy_from_slice(&start.to_ne_bytes());
        let mut e = Event::default();
        e.kind = EV_CHAR;
        let mut all = true;
        for i in 0..4u32 {
            e.a = b'a' as u32 + i;
            all &= push(&mut ring, &e);
        }
        assert!(all);
        e.a = b'z' as u32;
        assert!(!push(&mut ring, &e));
        let dropped = u32::from_ne_bytes(ring[IN_OFF_DROPPED..IN_OFF_DROPPED + 4].try_into().unwrap());
        let head = u32::from_ne_bytes(ring[IN_OFF_HEAD..IN_OFF_HEAD + 4].try_into().unwrap());
        assert_eq!((dropped, head), (1, 2));
        let pos = IN_OFF_EVENTS + ((0xFFFF_FFFFu32 & 3) as usize) * EVENT_BYTES;
        let got = Event::from_bytes(ring[pos..pos + EVENT_BYTES].try_into().unwrap());
        assert_eq!(got.a, b'b' as u32);
        let k = Event {
            kind: EV_WHEEL,
            flags: 1,
            mods: 0x0102,
            a: (-240i32) as u32,
            x: -5,
            y: 1080,
        };
        assert_eq!(
            k.to_bytes(),
            [7, 1, 0x02, 0x01, 0x10, 0xFF, 0xFF, 0xFF, 0xFB, 0xFF, 0xFF, 0xFF, 0x38, 0x04, 0, 0]
        );
        let mut bad = vec![0u8; IN_OFF_EVENTS + 64];
        let three = 3u32;
        bad[IN_OFF_CAPACITY..IN_OFF_CAPACITY + 4].copy_from_slice(&three.to_ne_bytes());
        assert!(!push(&mut bad, &e));
    }

    #[test]
    fn focus_routes_keys_characters_mouse_and_raw_input() {
        let none = Focus::default();
        let kb = Focus {
            kb: true,
            cursor: false,
            keep: false,
        };
        let kb_keep = Focus {
            kb: true,
            cursor: false,
            keep: true,
        };
        let cursor = Focus {
            kb: false,
            cursor: true,
            keep: false,
        };
        let both = Focus {
            kb: true,
            cursor: true,
            keep: false,
        };
        assert_eq!(route(WM_KEYDOWN, b'A' as usize, &none, false), Route::Pass);
        assert_eq!(route(WM_KEYDOWN, b'A' as usize, &kb, false), Route::Take);
        assert_eq!(route(WM_KEYDOWN, b'A' as usize, &kb_keep, false), Route::Take);
        assert_eq!(
            route(WM_SYSKEYDOWN, VK_F4 as usize, &kb, false),
            Route::Pass
        );
        assert_eq!(route(WM_KEYUP, b'A' as usize, &none, true), Route::Forward);
        assert_eq!(route(WM_KEYUP, b'A' as usize, &none, false), Route::Pass);
        assert_eq!(route(WM_CHAR, b'a' as usize, &kb, false), Route::Take);
        assert_eq!(route(WM_DEADCHAR, b'^' as usize, &kb, false), Route::Drop);
        assert_eq!(route(WM_SYSCHAR, b'f' as usize, &kb, false), Route::Drop);
        assert_eq!(route(WM_CHAR, b'a' as usize, &cursor, false), Route::Pass);
        assert_eq!(route(WM_MOUSEMOVE, 0, &kb, false), Route::Pass);
        assert_eq!(route(WM_LBUTTONDOWN, 0, &cursor, false), Route::Take);
        assert_eq!(route(WM_MOUSEWHEEL, 0, &both, false), Route::Take);
        assert_eq!(route(WM_XBUTTONUP, 0, &cursor, false), Route::Take);
        assert_eq!(route(WM_TIMER_FOR_TEST, 0, &both, false), Route::Pass);
        let mut fl = FrameLoop::default();
        assert!(!fl.owns(WM_LBUTTONDOWN, MK_LBUTTON, false));
        assert!(!fl.owns(WM_LBUTTONUP, 0, false));
        assert!(fl.owns(WM_NCLBUTTONDOWN, 2, false));
        assert!(fl.owns(WM_MOUSEMOVE, MK_LBUTTON, false));
        assert!(fl.owns(WM_LBUTTONUP, 0, false));
        assert!(!fl.owns(WM_LBUTTONUP, 0, false));
        assert!(!fl.owns(WM_MOUSEMOVE, 0, false));
        assert!(fl.owns(WM_LBUTTONUP, 0, true));
        assert!(fl.owns(WM_KEYDOWN, VK_F4 as usize, true));
        fl.owns(WM_NCLBUTTONDOWN, 2, false);
        assert!(!fl.owns(WM_MOUSEMOVE, 0, false));
        assert!(!fl.owns(WM_LBUTTONUP, 0, false));
        fl.owns(WM_NCLBUTTONDOWN, 2, false);
        assert!(!fl.owns(WM_LBUTTONDOWN, MK_LBUTTON, false));
        assert!(take_raw(true, &cursor));
        assert!(!take_raw(true, &kb_keep));
        assert!(take_raw(false, &kb));
        assert!(!take_raw(false, &kb_keep));
        assert!(!take_raw(false, &cursor));
    }

    const WM_TIMER_FOR_TEST: u32 = 0x0113;

    #[test]
    fn key_bits_and_button_helpers_match_windows_messages() {
        let lp = 1usize | (0x1E << 16) | (1 << 24) | (1 << 30);
        assert_eq!(
            key_bits(b'A' as usize, lp),
            0x41 | (0x1E << 8) | (1 << 16) | (1 << 17)
        );
        assert_eq!(button_of(WM_RBUTTONDBLCLK, 0), 1);
        assert_eq!(button_of(WM_MBUTTONUP, 0), 2);
        assert_eq!(button_of(WM_XBUTTONDOWN, (XBUTTON2 as usize) << 16), 4);
        assert_eq!(button_of(WM_XBUTTONDOWN, (XBUTTON1 as usize) << 16), 3);
        assert!(is_button_down(WM_LBUTTONDBLCLK));
        assert!(is_button_up(WM_XBUTTONUP));
        assert!(!is_button_down(WM_MOUSEWHEEL));
    }

    #[test]
    fn scale_point_maps_display_scaling_with_round_away_from_zero() {
        assert_eq!(scale_point((640, 360), 1280, 720, 1920, 1080), (960, 540));
        assert_eq!(scale_point((1279, 719), 1280, 720, 1920, 1080), (1919, 1079));
        assert_eq!(scale_point((1000, 500), 1536, 864, 1920, 1080), (1250, 625));
        assert_eq!(scale_point((1920, 1080), 3840, 2160, 1920, 1080), (960, 540));
        assert_eq!(scale_point((-3, 7), 1280, 720, 1920, 1080), (-5, 11));
        assert_eq!(scale_point((123, 45), 1920, 1080, 1920, 1080), (123, 45));
        assert_eq!(scale_point((123, 45), 0, 0, 1920, 1080), (123, 45));
    }

    #[test]
    fn cursor_modes_positions_and_step_source_behave() {
        let mut c = Cursor::default();
        c.size(1920, 1080);
        c.absolute(100, 200);
        assert_eq!((c.x, c.y), (100, 200));
        assert!(!c.step(10, 10));
        assert_eq!(c.x, 100);
        c.absolute(5000, -3);
        assert_eq!((c.x, c.y), (1919, 0));
        c.relative = true;
        c.center();
        assert_eq!((c.x, c.y), (960, 540));
        c.absolute(0, 0);
        assert_eq!(c.x, 960);
        assert!(c.step(-1000, 25));
        assert_eq!((c.x, c.y), (0, 565));
        c.place(0.5, 1.0);
        assert_eq!((c.x, c.y), (960, 1079));
        c.size(800, 600);
        assert_eq!((c.x, c.y), (799, 599));
        let mut s = StepSource::default();
        assert!(s.hook_counts(1000));
        s.raw(1000);
        assert!(!s.hook_counts(1000));
        assert!(!s.hook_counts(1499));
        assert!(s.hook_counts(1500));
        let mut px = vec![0u32; 32 * 32];
        draw_arrow(&mut px, 32, 32);
        assert_eq!(px[0], 0xFF00_0000);
        assert_eq!(px[2 * 32 + 1], 0xFFFF_FFFF);
        assert_eq!(px[31], 0);
        assert_eq!(px[31 * 32 + 31], 0);
    }

    #[test]
    fn cursor_mode_tracks_pinned_visibility_and_explicit_modes() {
        let mut c = Cursor::default();
        c.size(1920, 1080);
        let mut mode = CursorMode::default();
        assert!(mode.update(&mut c, 0, false, true));
        assert_eq!((c.x, c.y), (960, 540));
        c.step(250, -50);
        let mut kept = true;
        for _ in 0..100 {
            mode = CursorMode::default();
            mode.update(&mut c, 0, true, false);
            mode.update(&mut c, 0, false, false);
            kept &= c.x == 1210 && c.y == 490;
        }
        assert!(kept);
        mode.update(&mut c, 0, true, false);
        for i in 0..20 {
            c.absolute(950 + i, 540);
            mode.raw(&c, i as u64 * 10, 1, 0);
        }
        assert!(!mode.update(&mut c, 0, true, false));
        c.absolute(960, 540);
        for i in 0..30u64 {
            mode.raw(&c, 200 + i * 16, 0, 0);
        }
        assert!(!mode.pinned);
        for i in 0..10u64 {
            mode.raw(&c, 800 + i * 16, 6, -3);
        }
        assert!(mode.update(&mut c, 0, true, false));
        assert!(c.step(3, -4));
        assert_eq!((c.x, c.y), (963, 536));
        mode.observe_pointer(&c, 960, 540);
        assert!(mode.update(&mut c, 0, true, false));
        mode.observe_pointer(&c, 1010, 580);
        assert!(!mode.update(&mut c, 0, true, false));
        assert!(!mode.update(&mut c, 1, true, false));
        mode = CursorMode::default();
        assert!(!mode.update(&mut c, 0, true, false));
        assert!(mode.update(&mut c, 2, true, false));
        c.place(0.75, 0.25);
        mode.used_fallback = true;
        mode.background();
        assert!(mode.update(&mut c, 0, false, false));
        assert_eq!((c.x, c.y), (1440, 270));
        assert!(c.step(-8, 3));
        assert_eq!((c.x, c.y), (1432, 273));
        mode = CursorMode::default();
        assert!(!mode.update(&mut c, 0, true, true));
    }

    #[test]
    fn page_cursor_resumes_within_one_owner_and_window_motion_falls_back() {
        let mut c = Cursor::default();
        c.size(1920, 1080);
        let mut mode = CursorMode::default();
        let mut page = PageCursor::default();
        let mut mv = WindowMotion::default();
        assert!(!page.acquire("admin", &mut c, &mut mode));
        mode.update(&mut c, 0, false, true);
        c.step(118, 37);
        mode.used_fallback = true;
        let mut good = true;
        for _ in 0..100 {
            page.release(&c, &mode, false);
            c.center();
            let resume = page.acquire("admin", &mut c, &mut mode);
            good &= resume
                && mode.update(&mut c, 0, false, !resume)
                && c.x == 1078
                && c.y == 577;
        }
        assert!(good);
        page.release(&c, &mode, false);
        assert!(page.acquire("admin", &mut c, &mut mode));
        assert!(!mode.update(&mut c, 0, true, false));
        let mut aligned = true;
        for _ in 0..1000 {
            aligned &= mode.update(&mut c, 0, false, false);
            c.step(-8, 3);
            aligned &= !mode.update(&mut c, 0, true, false);
            c.absolute(1078, 577);
            aligned &= c.x == 1078 && c.y == 577;
        }
        assert!(aligned);
        mode.update(&mut c, 0, false, false);
        assert!(!mv.move_by(&mut c, 960, 540, true));
        assert!(mv.move_by(&mut c, 970, 535, true));
        assert_eq!((c.x, c.y), (1088, 572));
        assert!(!mv.move_by(&mut c, 960, 540, true));
        assert_eq!(c.x, 1088);
        assert!(!mv.move_by(&mut c, 971, 535, false));
        assert!(!mv.move_by(&mut c, 980, 535, true));
        page.release(&c, &mode, false);
        assert!(!page.acquire("creator", &mut c, &mut mode));
        assert!(!mode.used_fallback);
    }

    #[test]
    fn raw_consumption_keeps_keep_input_and_filtered_mouse_with_window() {
        let menu = Focus {
            kb: true,
            cursor: true,
            keep: false,
        };
        let keep = Focus {
            kb: true,
            cursor: true,
            keep: true,
        };
        let gameplay = Focus::default();
        assert!(!consume_raw(true, &menu, true));
        assert!(consume_raw(true, &menu, false));
        assert!(consume_raw(false, &menu, true));
        assert!(!consume_raw(true, &keep, true));
        assert!(!consume_raw(true, &gameplay, false));
    }
}
