pub const NODE_LOOK: u8 = 24;
pub const MAX_DEG: f32 = 100.0;
pub const SEND_MS: u64 = 200;
pub const AGAIN_MS: u64 = 3000;
pub const MOVE_M: f32 = 2.5;
pub const IK_HEAD: i32 = 1;

pub fn can_look(pos: [f32; 3], heading_deg: f32, at: [f32; 3]) -> bool {
    let dx = at[0] - pos[0];
    let dy = at[1] - pos[1];
    let len = (dx * dx + dy * dy).sqrt();
    if len < 0.5 {
        return false;
    }
    let h = heading_deg * 3.14159265 / 180.0;
    let (fx, fy) = (-h.sin(), h.cos());
    let cos_a = (dx * fx + dy * fy) / len;
    cos_a >= (MAX_DEG * 3.14159265 / 180.0).cos()
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Sender {
    pub sent_on: bool,
    pub sent_at: [f32; 3],
    pub sent_when: u64,
}

impl Sender {
    pub fn due(&self, on: bool, at: [f32; 3], now: u64) -> bool {
        if on != self.sent_on {
            return true;
        }
        if !on || now.saturating_sub(self.sent_when) < SEND_MS {
            return false;
        }
        if now.saturating_sub(self.sent_when) >= AGAIN_MS {
            return true;
        }
        let dx = at[0] - self.sent_at[0];
        let dy = at[1] - self.sent_at[1];
        let dz = at[2] - self.sent_at[2];
        dx * dx + dy * dy + dz * dz >= MOVE_M * MOVE_M
    }

    pub fn sent(&mut self, on: bool, at: [f32; 3], now: u64) {
        self.sent_on = on;
        if on {
            self.sent_at = at;
        }
        self.sent_when = now;
    }
}

pub fn write(on: bool, at: [f32; 3]) -> Vec<u8> {
    let mut d = vec![0u8; if on { 13 } else { 1 }];
    d[0] = if on { 1 } else { 0 };
    if on {
        for k in 0..3 {
            d[1 + k * 4..5 + k * 4].copy_from_slice(&at[k].to_le_bytes());
        }
    }
    d
}

pub fn read(d: &[u8]) -> Option<(bool, [f32; 3])> {
    if d.is_empty() {
        return None;
    }
    let on = (d[0] & 1) != 0;
    if !on {
        return Some((false, [0.0; 3]));
    }
    if d.len() < 13 {
        return None;
    }
    let mut at = [0.0f32; 3];
    for k in 0..3 {
        at[k] = f32::from_le_bytes(d[1 + k * 4..5 + k * 4].try_into().unwrap());
        if !at[k].is_finite() {
            return None;
        }
    }
    Some((true, at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_look_follows_the_camera_cone() {
        let pos = [0.0, 0.0, 0.0];
        let north = [0.0, 60.0, 1.0];
        let east = [60.0, 0.0, 0.0];
        let west = [-60.0, 0.0, 0.0];
        let south = [0.0, -60.0, 0.0];
        assert!(can_look(pos, 0.0, north));
        assert!(can_look(pos, 0.0, west));
        assert!(can_look(pos, 0.0, east));
        assert!(!can_look(pos, 0.0, south));
        assert!(can_look(pos, 180.0, south));
        assert!(can_look(pos, 90.0, west));
        assert!(!can_look(pos, 0.0, [0.1, 0.1, 0.0]));
    }

    #[test]
    fn sender_paces_start_stop_move_and_repeat() {
        let north = [0.0, 60.0, 1.0];
        let near = [1.0, 60.0, 1.0];
        let moved = [3.0, 60.0, 1.0];
        let mut s = Sender::default();
        let t = 1000;
        assert!(s.due(true, north, t));
        s.sent(true, north, t);
        assert!(!s.due(true, near, t + 300));
        assert!(!s.due(true, moved, t + 100));
        assert!(s.due(true, moved, t + 300));
        assert!(s.due(true, near, t + 3000));
        assert!(s.due(false, north, t + 10));
        s.sent(false, north, t + 10);
        assert!(!s.due(false, north, t + 5000));
    }

    #[test]
    fn wire_roundtrip_and_refusals() {
        let north = [0.0, 60.0, 1.0];
        let on_bytes = write(true, north);
        assert_eq!(on_bytes.len(), 13);
        let (on, at) = read(&on_bytes).unwrap();
        assert!(on);
        assert_eq!(at[1], 60.0);
        let off_bytes = write(false, north);
        assert_eq!(off_bytes.len(), 1);
        let (on, _) = read(&off_bytes).unwrap();
        assert!(!on);
        assert!(read(&[1, 0, 0]).is_none());
        assert!(read(&[]).is_none());
        let mut bad = on_bytes.clone();
        bad[1..5].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(read(&bad).is_none());
    }
}
