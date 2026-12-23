pub const NODE_TYPING: u8 = 27;
pub const MIN_GAP_MS: u64 = 250;
pub const REPEAT_MS: u64 = 5000;
pub const SHOW_MS: u64 = 12000;

pub fn write(on: bool) -> Vec<u8> {
    vec![u8::from(on)]
}

pub fn read(data: &[u8], on: &mut bool) -> bool {
    if data.is_empty() {
        return false;
    }
    *on = data[0] == 1;
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sender {
    pub said: bool,
    pub any: bool,
    pub at: u64,
}

impl Sender {
    pub fn due(&self, on: bool, now: u64) -> bool {
        if !self.any {
            return on;
        }
        if on != self.said {
            return now.wrapping_sub(self.at) >= MIN_GAP_MS;
        }
        on && now.wrapping_sub(self.at) >= REPEAT_MS
    }

    pub fn done(&mut self, on: bool, now: u64) {
        self.said = on;
        self.any = true;
        self.at = now;
    }
}

pub fn shown(on: bool, heard_at: u64, now: u64) -> bool {
    on && now >= heard_at && now - heard_at < SHOW_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_read_round_trip_and_extra_bytes_ignored() {
        let mut on = false;
        assert!(read(&write(true), &mut on) && on);
        assert!(read(&write(false), &mut on) && !on);
        assert!(!read(&[], &mut on));
        assert!(read(&[1, 9, 9], &mut on) && on);
        assert!(read(&[2], &mut on) && !on);
    }

    #[test]
    fn sender_gap_repeat_and_done_rules() {
        let mut s = Sender::default();
        assert!(!s.due(false, 1000));
        assert!(s.due(true, 1000));
        s.done(true, 1000);
        assert!(!s.due(true, 1100));
        assert!(!s.due(false, 1100));
        assert!(s.due(false, 1250));
        assert!(s.due(true, 1000 + REPEAT_MS));
        s.done(false, 1300);
        assert!(!s.due(false, 99999));
        assert!(!s.due(true, 1400));
        assert!(s.due(true, 1550));
    }

    #[test]
    fn shown_window_and_future_heard_time() {
        assert!(shown(true, 5000, 5000));
        assert!(shown(true, 5000, 5000 + SHOW_MS - 1));
        assert!(!shown(true, 5000, 5000 + SHOW_MS));
        assert!(!shown(false, 5000, 5001));
        assert!(!shown(true, 6000, 5000));
        assert!(REPEAT_MS * 2 < SHOW_MS);
    }
}
