pub const R_RAW_DATA: usize = 0;
pub const R_RAW_BUFFER: usize = 1;
pub const R_BUTTON_POLL: usize = 2;
pub const R_COUNT: usize = 3;

pub const RIM_TYPEMOUSE: u32 = 0;
pub const RIM_TYPEKEYBOARD: u32 = 1;

pub const RI_MOUSE_LEFT_BUTTON_DOWN: u16 = 0x0001;
pub const RI_MOUSE_RIGHT_BUTTON_DOWN: u16 = 0x0002;
pub const RI_MOUSE_MIDDLE_BUTTON_DOWN: u16 = 0x0004;
pub const RI_MOUSE_LEFT_BUTTON_UP: u16 = 0x0008;
pub const RI_MOUSE_RIGHT_BUTTON_UP: u16 = 0x0010;
pub const RI_MOUSE_MIDDLE_BUTTON_UP: u16 = 0x0020;
pub const RI_MOUSE_BUTTON_4_DOWN: u16 = 0x0040;
pub const RI_MOUSE_BUTTON_4_UP: u16 = 0x0080;
pub const RI_MOUSE_BUTTON_5_DOWN: u16 = 0x0100;
pub const RI_MOUSE_BUTTON_5_UP: u16 = 0x0200;
pub const RI_MOUSE_WHEEL: u16 = 0x0400;
pub const RI_MOUSE_HWHEEL: u16 = 0x0800;

pub const MOUSE_MOVE_RELATIVE: u16 = 0;
pub const MOUSE_MOVE_ABSOLUTE: u16 = 0x0001;
pub const MOUSE_VIRTUAL_DESKTOP: u16 = 0x0002;

pub const WHEEL_DELTA: u32 = 120;

pub const VK_LBUTTON: i32 = 0x01;
pub const VK_RBUTTON: i32 = 0x02;
pub const VK_CANCEL: i32 = 0x03;
pub const VK_MBUTTON: i32 = 0x04;
pub const VK_XBUTTON1: i32 = 0x05;
pub const VK_XBUTTON2: i32 = 0x06;

pub const HEADER_BYTES: usize = 8 + 2 * std::mem::size_of::<usize>();
pub const DATA_OFFSET: usize = HEADER_BYTES;
pub const MOUSE_BYTES: usize = 24;
pub const KEYBOARD_BYTES: usize = 16;
pub const MOUSE_REPORT_BYTES: usize = HEADER_BYTES + MOUSE_BYTES;
pub const KEYBOARD_REPORT_BYTES: usize = HEADER_BYTES + KEYBOARD_BYTES;

pub fn route_name(r: usize) -> &'static str {
    match r {
        R_RAW_DATA => "GetRawInputData",
        R_RAW_BUFFER => "GetRawInputBuffer",
        R_BUTTON_POLL => "GetAsyncKeyState",
        _ => "?",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Held {
    pub reports: [u64; R_COUNT],
    pub motion: u64,
    pub buttons: u64,
    pub wheel: u64,
}

impl Held {
    pub fn any(&self) -> bool {
        self.reports.iter().any(|&n| n != 0)
    }

    pub fn add(&mut self, o: &Held) {
        for r in 0..R_COUNT {
            self.reports[r] += o.reports[r];
        }
        self.motion += o.motion;
        self.buttons += o.buttons;
        self.wheel += o.wheel;
    }
}

pub fn is_mouse_button_vk(vk: i32) -> bool {
    matches!(
        vk,
        VK_LBUTTON | VK_RBUTTON | VK_MBUTTON | VK_XBUTTON1 | VK_XBUTTON2
    )
}

pub fn button_changes(flags: u16) -> i32 {
    let b = flags & !(RI_MOUSE_WHEEL | RI_MOUSE_HWHEEL);
    let mut n = 0;
    let mut bit: u16 = 1;
    while bit != 0 && bit <= RI_MOUSE_BUTTON_5_UP {
        if b & bit != 0 {
            n += 1;
        }
        bit = bit.wrapping_shl(1);
    }
    n
}

fn read_u16(b: &[u8], at: usize) -> u16 {
    u16::from_ne_bytes([b[at], b[at + 1]])
}

fn read_u32(b: &[u8], at: usize) -> u32 {
    u32::from_ne_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn read_i32(b: &[u8], at: usize) -> i32 {
    i32::from_ne_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn write_u16(b: &mut [u8], at: usize, v: u16) {
    b[at..at + 2].copy_from_slice(&v.to_ne_bytes());
}

fn write_u32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_ne_bytes());
}

pub fn scrub_report(report: &mut [u8], held: &mut Held, route: usize) -> bool {
    if report.len() < MOUSE_REPORT_BYTES || read_u32(report, 0) != RIM_TYPEMOUSE {
        return false;
    }
    let d = DATA_OFFSET;
    let mut us_flags = read_u16(report, d);
    let ul_buttons = read_u32(report, d + 4);
    let button_flags = (ul_buttons & 0xFFFF) as u16;
    let button_data = (ul_buttons >> 16) as u16;
    let last_x = read_i32(report, d + 12);
    let last_y = read_i32(report, d + 16);
    if us_flags & MOUSE_MOVE_ABSOLUTE == 0 {
        held.motion += (i64::from(last_x)).abs() as u64 + (i64::from(last_y)).abs() as u64;
    }
    held.buttons += button_changes(button_flags) as u64;
    if button_flags & (RI_MOUSE_WHEEL | RI_MOUSE_HWHEEL) != 0 {
        let notches = (button_data as i16).unsigned_abs() as u32 / WHEEL_DELTA;
        held.wheel += if notches > 0 { u64::from(notches) } else { 1 };
    }
    us_flags &= !(MOUSE_MOVE_ABSOLUTE | MOUSE_VIRTUAL_DESKTOP);
    write_u16(report, d, us_flags);
    write_i32_zero(report, d + 12);
    write_i32_zero(report, d + 16);
    write_u32(report, d + 4, 0);
    write_u32(report, d + 8, 0);
    if route < R_COUNT {
        held.reports[route] += 1;
    }
    true
}

fn write_i32_zero(b: &mut [u8], at: usize) {
    write_u32(b, at, 0);
}

pub fn scrub_data(data: Option<&mut [u8]>, got: u32, held: &mut Held) -> bool {
    if got == u32::MAX || (got as usize) < MOUSE_REPORT_BYTES {
        return false;
    }
    let Some(buf) = data else {
        return false;
    };
    if buf.len() < MOUSE_REPORT_BYTES {
        return false;
    }
    scrub_report(buf, held, R_RAW_DATA)
}

pub fn scrub_buffer(
    buffer: Option<&mut [u8]>,
    count: u32,
    bytes: u32,
    held: &mut Held,
    take: bool,
) -> i32 {
    if count == u32::MAX {
        return 0;
    }
    let Some(buf) = buffer else {
        return 0;
    };
    let len = bytes as usize;
    if len > buf.len() {
        return 0;
    }
    let base = buf.as_ptr() as usize;
    let align = std::mem::size_of::<usize>();
    let mut pos = 0usize;
    let mut n = 0i32;
    for _ in 0..count {
        if len.saturating_sub(pos) < HEADER_BYTES {
            break;
        }
        let dw_type = read_u32(buf, pos);
        let dw_size = read_u32(buf, pos + 4) as usize;
        if dw_size < HEADER_BYTES || dw_size > len - pos {
            break;
        }
        if dw_type == RIM_TYPEMOUSE && dw_size >= MOUSE_REPORT_BYTES && take {
            scrub_report(&mut buf[pos..pos + dw_size], held, R_RAW_BUFFER);
            n += 1;
        } else if dw_type == RIM_TYPEMOUSE && dw_size >= MOUSE_REPORT_BYTES {
            n += 1;
        }
        let next_abs = (base + pos + dw_size + align - 1) & !(align - 1);
        let next = next_abs - base;
        if next <= pos {
            break;
        }
        pos = next;
    }
    n
}

pub fn summary(h: &Held, ms: u64, why: &str) -> String {
    if !h.any() {
        let extra = if ms >= 1000 {
            " (the mouse did not move; or, if the camera turned all the same, the game reads the mouse another way)"
        } else {
            ""
        };
        return format!(
            "mouse: back to the game after {:.1} s ({}); it read nothing through GetRawInputData, GetRawInputBuffer or GetAsyncKeyState meanwhile{}",
            ms as f64 / 1000.0,
            why,
            extra
        );
    }
    format!(
        "mouse: back to the game after {:.1} s ({}); held back: {} raw report(s) through GetRawInputData, {} through GetRawInputBuffer (motion {} counts, {} button change(s), {} wheel notch(es)), {} button poll(s) through GetAsyncKeyState",
        ms as f64 / 1000.0,
        why,
        h.reports[R_RAW_DATA],
        h.reports[R_RAW_BUFFER],
        h.motion,
        h.buttons,
        h.wheel,
        h.reports[R_BUTTON_POLL]
    )
}

pub fn reason(page_has_cursor: bool, blocked_by: &str) -> String {
    if page_has_cursor {
        return "a page holds the cursor".to_string();
    }
    if !blocked_by.is_empty() {
        return format!("SetGameMouseBlocked by {}", blocked_by);
    }
    String::new()
}

pub fn next_for(held: usize, real: usize, hook: usize, older_client: bool) -> usize {
    if held == 0 || held == hook {
        return 0;
    }
    if held == real || older_client {
        return real;
    }
    held
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Chain {
    pub lo: usize,
    pub hi: usize,
    pub next: usize,
}

pub fn next_of(chains: &[Chain], caller: usize, real: usize) -> usize {
    for c in chains {
        if caller >= c.lo && caller < c.hi {
            return c.next;
        }
    }
    real
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_u16(b: &mut [u8], at: usize, v: u16) {
        b[at..at + 2].copy_from_slice(&v.to_ne_bytes());
    }

    fn put_u32(b: &mut [u8], at: usize, v: u32) {
        b[at..at + 4].copy_from_slice(&v.to_ne_bytes());
    }

    fn put_i32(b: &mut [u8], at: usize, v: i32) {
        b[at..at + 4].copy_from_slice(&v.to_ne_bytes());
    }

    fn mouse_report(
        dx: i32,
        dy: i32,
        flags: u16,
        data: u16,
        move_flags: u16,
    ) -> Vec<u8> {
        let mut b = vec![0u8; MOUSE_REPORT_BYTES];
        put_u32(&mut b, 0, RIM_TYPEMOUSE);
        put_u32(&mut b, 4, MOUSE_REPORT_BYTES as u32);
        put_u16(&mut b, DATA_OFFSET, move_flags);
        put_u32(
            &mut b,
            DATA_OFFSET + 4,
            u32::from(flags) | (u32::from(data) << 16),
        );
        put_u32(&mut b, DATA_OFFSET + 8, 0x5);
        put_i32(&mut b, DATA_OFFSET + 12, dx);
        put_i32(&mut b, DATA_OFFSET + 16, dy);
        b
    }

    fn keyboard_report(vkey: u16) -> Vec<u8> {
        let mut b = vec![0u8; KEYBOARD_REPORT_BYTES];
        put_u32(&mut b, 0, RIM_TYPEKEYBOARD);
        put_u32(&mut b, 4, KEYBOARD_REPORT_BYTES as u32);
        put_u16(&mut b, DATA_OFFSET + 6, vkey);
        b
    }

    fn emptied(b: &[u8]) -> bool {
        let flags = read_u16(b, DATA_OFFSET);
        let buttons = read_u32(b, DATA_OFFSET + 4);
        let raw = read_u32(b, DATA_OFFSET + 8);
        let last_x = read_i32(b, DATA_OFFSET + 12);
        let last_y = read_i32(b, DATA_OFFSET + 16);
        last_x == 0
            && last_y == 0
            && buttons == 0
            && raw == 0
            && flags & MOUSE_MOVE_ABSOLUTE == 0
    }

    #[test]
    fn relative_mouse_report_is_counted_and_emptied() {
        let mut h = Held::default();
        let mut ri = mouse_report(-12, 30, 0, 0, MOUSE_MOVE_RELATIVE);
        assert!(scrub_report(&mut ri, &mut h, R_RAW_DATA));
        assert!(emptied(&ri));
        assert_eq!(h.motion, 42);
        assert_eq!(h.reports[R_RAW_DATA], 1);
        assert_eq!(h.reports[R_RAW_BUFFER], 0);
        assert_eq!((h.buttons, h.wheel), (0, 0));
        assert!(h.any());
    }

    #[test]
    fn absolute_report_becomes_relative_zero_without_virtual_desktop() {
        let mut h = Held::default();
        let mut ri = mouse_report(32768, 32768, 0, 0, MOUSE_MOVE_ABSOLUTE | MOUSE_VIRTUAL_DESKTOP);
        assert!(scrub_report(&mut ri, &mut h, R_RAW_DATA));
        assert!(emptied(&ri));
        assert_eq!(read_u16(&ri, DATA_OFFSET) & MOUSE_VIRTUAL_DESKTOP, 0);
        assert_eq!(h.motion, 0);
    }

    #[test]
    fn buttons_and_wheel_are_counted_separately() {
        let mut h = Held::default();
        let mut ri = mouse_report(
            0,
            0,
            RI_MOUSE_LEFT_BUTTON_DOWN | RI_MOUSE_RIGHT_BUTTON_UP,
            0,
            0,
        );
        assert!(scrub_report(&mut ri, &mut h, R_RAW_DATA));
        assert_eq!(h.buttons, 2);
        assert!(emptied(&ri));
        let mut wheel = mouse_report(0, 0, RI_MOUSE_WHEEL, 2 * WHEEL_DELTA as u16, 0);
        scrub_report(&mut wheel, &mut h, R_RAW_DATA);
        assert_eq!(h.buttons, 2);
        assert_eq!(h.wheel, 2);
        let mut fine = mouse_report(0, 0, RI_MOUSE_WHEEL, 30, 0);
        scrub_report(&mut fine, &mut h, R_RAW_DATA);
        assert_eq!(h.wheel, 3);
        let mut back = mouse_report(0, 0, RI_MOUSE_HWHEEL, (-(WHEEL_DELTA as i16)) as u16, 0);
        scrub_report(&mut back, &mut h, R_RAW_DATA);
        assert_eq!(h.wheel, 4);
        assert!(emptied(&back));
        assert_eq!(
            button_changes(
                RI_MOUSE_BUTTON_4_DOWN | RI_MOUSE_BUTTON_5_UP | RI_MOUSE_WHEEL
            ),
            2
        );
    }

    #[test]
    fn keyboard_report_is_left_alone() {
        let mut h = Held::default();
        let mut ri = keyboard_report(b'W' as u16);
        assert!(!scrub_report(&mut ri, &mut h, R_RAW_DATA));
        assert_eq!(read_u16(&ri, DATA_OFFSET + 6), b'W' as u16);
        assert!(!h.any());
    }

    #[test]
    fn scrub_data_checks_size_and_empties_a_whole_report() {
        let mut h = Held::default();
        let mut ri = mouse_report(5, 5, 0, 0, 0);
        assert!(!scrub_data(None, MOUSE_REPORT_BYTES as u32, &mut h));
        assert!(!scrub_data(Some(&mut ri), u32::MAX, &mut h));
        assert!(!scrub_data(Some(&mut ri), HEADER_BYTES as u32, &mut h));
        assert_eq!(read_i32(&ri, DATA_OFFSET + 12), 5);
        assert!(scrub_data(Some(&mut ri), MOUSE_REPORT_BYTES as u32, &mut h));
        assert!(emptied(&ri));
    }

    #[test]
    fn scrub_buffer_walks_aligned_reports_and_respects_take() {
        let mut buf = vec![0u8; 256];
        let a = mouse_report(10, 0, RI_MOUSE_LEFT_BUTTON_DOWN, 0, 0);
        let k = keyboard_report(b'A' as u16);
        let b = mouse_report(0, -7, 0, 0, 0);
        let align = std::mem::size_of::<usize>();
        let aligned = |at: usize| (at + align - 1) & !(align - 1);
        let mut at = 0usize;
        let mut starts = Vec::new();
        for r in [&a, &k, &b] {
            at = aligned(at);
            starts.push(at);
            buf[at..at + r.len()].copy_from_slice(r);
            at += r.len();
        }
        let bytes = at as u32;
        let mut copy = buf.clone();
        let mut look = Held::default();
        assert_eq!(
            scrub_buffer(Some(&mut copy), 3, bytes, &mut look, false),
            2
        );
        assert_eq!(copy, buf);
        assert!(!look.any());
        let mut h = Held::default();
        assert_eq!(scrub_buffer(Some(&mut buf), 3, bytes, &mut h, true), 2);
        assert!(emptied(&buf[starts[0]..starts[0] + MOUSE_REPORT_BYTES]));
        assert_eq!(
            read_u16(&buf, starts[1] + DATA_OFFSET + 6),
            b'A' as u16
        );
        assert!(emptied(&buf[starts[2]..starts[2] + MOUSE_REPORT_BYTES]));
        assert_eq!(h.reports[R_RAW_BUFFER], 2);
        assert_eq!(h.reports[R_RAW_DATA], 0);
        assert_eq!((h.motion, h.buttons), (17, 1));
    }

    #[test]
    fn scrub_buffer_never_reads_past_the_buffer_or_bad_sizes() {
        let mut buf = vec![0u8; 128];
        let a = mouse_report(3, 3, 0, 0, 0);
        buf[..a.len()].copy_from_slice(&a);
        let mut h = Held::default();
        assert_eq!(
            scrub_buffer(Some(&mut buf), 5, MOUSE_REPORT_BYTES as u32, &mut h, true),
            1
        );
        let mut bad = mouse_report(9, 9, 0, 0, 0);
        bad[4..8].copy_from_slice(&4096u32.to_ne_bytes());
        buf[..bad.len()].copy_from_slice(&bad);
        assert_eq!(scrub_buffer(Some(&mut buf), 1, 128, &mut h, true), 0);
        bad[4..8].copy_from_slice(&2u32.to_ne_bytes());
        buf[..bad.len()].copy_from_slice(&bad);
        assert_eq!(scrub_buffer(Some(&mut buf), 1, 128, &mut h, true), 0);
        assert_eq!(scrub_buffer(None, 1, 128, &mut h, true), 0);
        assert_eq!(scrub_buffer(Some(&mut buf), u32::MAX, 128, &mut h, true), 0);
        let mut short = mouse_report(1, 1, 0, 0, 0);
        short[4..8].copy_from_slice(&((HEADER_BYTES + 4) as u32).to_ne_bytes());
        buf[..short.len()].copy_from_slice(&short);
        assert_eq!(scrub_buffer(Some(&mut buf), 1, 128, &mut h, true), 0);
    }

    #[test]
    fn button_vk_helpers_reason_summary_and_held_sums() {
        assert!(is_mouse_button_vk(VK_LBUTTON));
        assert!(is_mouse_button_vk(VK_RBUTTON));
        assert!(is_mouse_button_vk(VK_MBUTTON));
        assert!(is_mouse_button_vk(VK_XBUTTON1));
        assert!(is_mouse_button_vk(VK_XBUTTON2));
        assert!(!is_mouse_button_vk(VK_CANCEL));
        assert!(!is_mouse_button_vk('W' as i32));
        assert!(!is_mouse_button_vk(0));
        assert_eq!(reason(true, "lcore-rpchat"), "a page holds the cursor");
        assert_eq!(
            reason(false, "lcore-rpchat"),
            "SetGameMouseBlocked by lcore-rpchat"
        );
        assert!(reason(false, "").is_empty());
        let mut h = Held::default();
        h.reports[R_RAW_DATA] = 312;
        h.reports[R_BUTTON_POLL] = 12;
        h.motion = 1840;
        h.buttons = 3;
        let line = summary(&h, 4200, "a page holds the cursor");
        assert!(line.contains("4.2 s (a page holds the cursor)"));
        assert!(line.contains("312 raw report(s) through GetRawInputData"));
        assert!(line.contains("motion 1840 counts, 3 button change(s)"));
        assert!(line.contains("12 button poll(s) through GetAsyncKeyState"));
        let none = summary(&Held::default(), 3000, "a page holds the cursor");
        assert!(none.contains("read nothing"));
        assert!(none.contains("another way"));
        assert!(none.contains("did not move"));
        assert!(!summary(&Held::default(), 300, "x").contains("another way"));
        let mut sum = Held::default();
        sum.add(&h);
        sum.add(&h);
        assert_eq!(sum.reports[R_RAW_DATA], 624);
        assert_eq!(sum.motion, 3680);
    }

    #[test]
    fn import_chains_choose_next_or_user32() {
        let real = 0x1000usize;
        let hook = 0x2000usize;
        let other = 0x3000usize;
        assert_eq!(next_for(real, real, hook, false), real);
        assert_eq!(next_for(other, real, hook, false), other);
        assert_eq!(next_for(other, real, hook, true), real);
        assert_eq!(next_for(hook, real, hook, false), 0);
        assert_eq!(next_for(0, real, hook, false), 0);
        let chains = [
            Chain {
                lo: 0x400000,
                hi: 0x500000,
                next: other,
            },
            Chain {
                lo: 0x700000,
                hi: 0x710000,
                next: 0x4000,
            },
        ];
        assert_eq!(next_of(&chains, 0x401234, real), other);
        assert_eq!(next_of(&chains, 0x70FFFF, real), 0x4000);
        assert_eq!(next_of(&chains, 0x500000, real), real);
        assert_eq!(next_of(&chains, 0x3FF000, real), real);
        assert_eq!(next_of(&[], 0x401234, real), real);
    }
}
