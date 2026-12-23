use crate::arm;

pub const MAX_LATENESS_MS: i32 = 500;

pub fn decode(data: &[u8]) -> u32 {
    if data.len() != 8 {
        return 0;
    }
    let hash = u64::from_le_bytes(data.try_into().unwrap());
    if (hash >> 32) != 0 {
        return 0;
    }
    arm::normalize(hash)
}

pub fn may_play(late: i32, ready: bool, wanted: u32, held: u32) -> bool {
    late >= 0 && late <= MAX_LATENESS_MS && ready && wanted != 0 && held == wanted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_accepts_only_the_eight_byte_le_hash() {
        const HASH: u32 = 0x362C_337E;
        let packet = [0x7e, 0x33, 0x2c, 0x36, 0, 0, 0, 0];
        assert_eq!(decode(&packet), HASH);
        assert_eq!(decode(&packet[..7]), 0);
        assert_eq!(decode(&[]), 0);
        let mut wide = packet;
        wide[7] = 1;
        assert_eq!(decode(&wide), 0);
        let hands = [0x4f, 0x78, 0x95, 0x55, 0, 0, 0, 0];
        assert_eq!(decode(&hands), 0);
    }

    #[test]
    fn playout_window_and_ready_and_weapon_match() {
        const HASH: u32 = 0x362C_337E;
        assert!(may_play(500, true, HASH, HASH));
        assert!(!may_play(501, true, HASH, HASH));
        assert!(!may_play(-1, true, HASH, HASH));
        assert!(!may_play(0, false, HASH, HASH));
        assert!(!may_play(0, true, HASH, HASH + 1));
        assert!(!may_play(0, true, HASH, 0));
        assert!(!may_play(0, true, 0, 0));
    }
}
