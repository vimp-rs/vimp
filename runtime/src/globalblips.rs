use std::collections::{BTreeMap, BTreeSet};

pub const K_MESSAGE: u8 = 25;
pub const K_HELLO: u8 = 52;
pub const K_MAX_PLAYERS: usize = 255;
pub const K_PLAYERS_PER_PACKET: usize = 32;
pub const K_STALE_AFTER_MS: u64 = 3000;
pub const K_HEADER: usize = 10;
pub const K_ENTRY: usize = 14;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Position {
    pub id: u16,
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Packet {
    pub seq: u32,
    pub part: u8,
    pub parts: u8,
    pub players: Vec<Position>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyResult {
    Invalid,
    Ignored,
    Pending,
    Applied,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Pending {
    active: bool,
    seq: u32,
    parts: u8,
    started_at: u64,
    chunks: Vec<Vec<Position>>,
    seen: Vec<bool>,
}

impl Pending {
    fn clear(&mut self) {
        *self = Pending::default();
    }
}

fn max_parts() -> u8 {
    ((K_MAX_PLAYERS + K_PLAYERS_PER_PACKET - 1) / K_PLAYERS_PER_PACKET) as u8
}

pub fn parse(b: &[u8]) -> Option<Packet> {
    if b.len() < K_HEADER || b[0] != b'V' || b[1] != b'M' || b[2] != K_MESSAGE {
        return None;
    }
    let seq = u32::from_le_bytes([b[3], b[4], b[5], b[6]]);
    let part = b[7];
    let parts = b[8];
    let count = b[9] as usize;
    if parts == 0
        || part >= parts
        || parts > max_parts()
        || count > K_PLAYERS_PER_PACKET
        || (parts > 1 && count == 0)
        || b.len() != K_HEADER + count * K_ENTRY
    {
        return None;
    }
    let mut ids = BTreeSet::new();
    let mut players = Vec::with_capacity(count);
    let mut at = K_HEADER;
    for _ in 0..count {
        let id = u16::from_le_bytes([b[at], b[at + 1]]);
        let x = f32::from_le_bytes([b[at + 2], b[at + 3], b[at + 4], b[at + 5]]);
        let y = f32::from_le_bytes([b[at + 6], b[at + 7], b[at + 8], b[at + 9]]);
        let z = f32::from_le_bytes([b[at + 10], b[at + 11], b[at + 12], b[at + 13]]);
        if id == 0 || !ids.insert(id) || !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return None;
        }
        players.push(Position { id, x, y, z });
        at += K_ENTRY;
    }
    Some(Packet { seq, part, parts, players })
}

fn newer(a: u32, b: u32) -> bool {
    (a.wrapping_sub(b) as i32) > 0
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    positions: BTreeMap<u16, Position>,
    pending: Pending,
    applied_seq: u32,
    applied_at: u64,
    has_applied: bool,
}

impl State {
    pub fn new() -> Self {
        State::default()
    }

    pub fn accept(&mut self, packet: &Packet, now: u64) -> ApplyResult {
        if packet.parts == 0
            || packet.part >= packet.parts
            || packet.parts > max_parts()
            || packet.players.len() > K_PLAYERS_PER_PACKET
            || (packet.parts > 1 && packet.players.is_empty())
        {
            return ApplyResult::Invalid;
        }
        if self.has_applied && !newer(packet.seq, self.applied_seq) {
            return ApplyResult::Ignored;
        }
        if self.pending.active && now >= self.pending.started_at && now - self.pending.started_at > K_STALE_AFTER_MS {
            self.pending.clear();
        }
        if self.pending.active && packet.seq != self.pending.seq {
            if !newer(packet.seq, self.pending.seq) {
                return ApplyResult::Ignored;
            }
            self.pending.clear();
        }
        if !self.pending.active {
            self.pending.active = true;
            self.pending.seq = packet.seq;
            self.pending.parts = packet.parts;
            self.pending.started_at = now;
            self.pending.chunks = vec![Vec::new(); packet.parts as usize];
            self.pending.seen = vec![false; packet.parts as usize];
        } else if self.pending.parts != packet.parts {
            self.pending.clear();
            return ApplyResult::Invalid;
        }
        if self.pending.seen[packet.part as usize] {
            return ApplyResult::Ignored;
        }
        let mut ids = BTreeSet::new();
        for p in &packet.players {
            if p.id == 0
                || !p.x.is_finite()
                || !p.y.is_finite()
                || !p.z.is_finite()
                || !ids.insert(p.id)
            {
                self.pending.clear();
                return ApplyResult::Invalid;
            }
        }
        self.pending.chunks[packet.part as usize] = packet.players.clone();
        self.pending.seen[packet.part as usize] = true;
        if self.pending.seen.iter().any(|&s| !s) {
            return ApplyResult::Pending;
        }
        let mut complete: BTreeMap<u16, Position> = BTreeMap::new();
        for chunk in &self.pending.chunks {
            for p in chunk {
                if complete.contains_key(&p.id) {
                    self.pending.clear();
                    return ApplyResult::Invalid;
                }
                complete.insert(p.id, *p);
                if complete.len() > K_MAX_PLAYERS {
                    self.pending.clear();
                    return ApplyResult::Invalid;
                }
            }
        }
        self.positions = complete;
        self.applied_seq = packet.seq;
        self.applied_at = now;
        self.has_applied = true;
        self.pending.clear();
        ApplyResult::Applied
    }

    pub fn expire(&mut self, now: u64) -> bool {
        if !self.has_applied
            || now < self.applied_at
            || now - self.applied_at <= K_STALE_AFTER_MS
            || self.positions.is_empty()
        {
            return false;
        }
        self.positions.clear();
        true
    }

    pub fn outside_range(&self, mut is_in_range: impl FnMut(u16) -> bool) -> Vec<Position> {
        self.positions
            .iter()
            .filter(|(id, _)| !is_in_range(**id))
            .map(|(_, p)| *p)
            .collect()
    }

    pub fn positions(&self) -> &BTreeMap<u16, Position> {
        &self.positions
    }

    pub fn reset(&mut self) {
        self.positions.clear();
        self.pending.clear();
        self.applied_seq = 0;
        self.applied_at = 0;
        self.has_applied = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(seq: u32, part: u8, parts: u8, players: &[Position]) -> Vec<u8> {
        let mut b = vec![b'V', b'M', K_MESSAGE];
        b.extend_from_slice(&seq.to_le_bytes());
        b.push(part);
        b.push(parts);
        b.push(players.len() as u8);
        for p in players {
            b.extend_from_slice(&p.id.to_le_bytes());
            b.extend_from_slice(&p.x.to_le_bytes());
            b.extend_from_slice(&p.y.to_le_bytes());
            b.extend_from_slice(&p.z.to_le_bytes());
        }
        b
    }

    fn p(id: u16, x: f32, y: f32, z: f32) -> Position {
        Position { id, x, y, z }
    }

    #[test]
    fn snapshots_apply_expire_and_reset() {
        let mut state = State::default();
        let first = encode(10, 0, 2, &[p(1, 1.0, 2.0, 3.0)]);
        let packet = parse(&first).unwrap();
        assert_eq!(state.accept(&packet, 1000), ApplyResult::Pending);
        assert!(state.positions().is_empty());
        let old = encode(9, 1, 2, &[p(2, 4.0, 5.0, 6.0)]);
        let packet = parse(&old).unwrap();
        assert_eq!(state.accept(&packet, 1001), ApplyResult::Ignored);
        let second = encode(10, 1, 2, &[p(2, 4.0, 5.0, 6.0)]);
        let packet = parse(&second).unwrap();
        assert_eq!(state.accept(&packet, 1002), ApplyResult::Applied);
        assert!(state.positions().len() == 2 && state.positions()[&2].z == 6.0);
        let outside = state.outside_range(|id| id == 1);
        assert!(outside.len() == 1 && outside[0].id == 2);
        let outside = state.outside_range(|id| id == 2);
        assert!(outside.len() == 1 && outside[0].id == 1);

        let partial = encode(11, 0, 2, &[p(1, 7.0, 8.0, 9.0)]);
        let packet = parse(&partial).unwrap();
        assert_eq!(state.accept(&packet, 1050), ApplyResult::Pending);
        assert!(state.positions()[&1].x == 1.0 && state.positions()[&2].x == 4.0);

        let next = encode(12, 0, 1, &[p(2, 9.0, 8.0, 7.0)]);
        let packet = parse(&next).unwrap();
        assert_eq!(state.accept(&packet, 1100), ApplyResult::Applied);
        assert!(state.positions().len() == 1 && state.positions()[&2].x == 9.0);
        assert!(!state.expire(4100));
        assert!(state.expire(4101) && state.positions().is_empty());

        let nonfinite = encode(12, 0, 1, &[p(3, f32::NAN, 0.0, 0.0)]);
        assert!(parse(&nonfinite).is_none());
        let bad_part = encode(12, 1, 1, &[p(3, 0.0, 0.0, 0.0)]);
        assert!(parse(&bad_part).is_none());
        let too_many_parts = encode(12, 0, 9, &[p(3, 0.0, 0.0, 0.0)]);
        assert!(parse(&too_many_parts).is_none());
        let many: Vec<Position> = (1..=33).map(|i| p(i, 0.0, 0.0, 0.0)).collect();
        let oversized = encode(12, 0, 1, &many);
        assert!(parse(&oversized).is_none());
        let duplicate = encode(12, 0, 1, &[p(3, 0.0, 0.0, 0.0), p(3, 1.0, 1.0, 1.0)]);
        assert!(parse(&duplicate).is_none());

        let packet = parse(&next).unwrap();
        assert_eq!(state.accept(&packet, 4200), ApplyResult::Ignored);
        state.reset();
        assert!(state.positions().is_empty());
        let restarted = encode(1, 0, 1, &[p(3, 1.0, 1.0, 1.0)]);
        let packet = parse(&restarted).unwrap();
        assert_eq!(state.accept(&packet, 4300), ApplyResult::Applied);
    }
}
