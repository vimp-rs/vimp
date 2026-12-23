use crate::codec::{write_u16, write_u32, write_u8, Reader};
use crate::error::WireError;
use crate::frame::{begin, expect_kind, finish, Frame, Kind, MAX_DATAGRAM, HEADER_LEN};
use crate::pose::{Pose, POSE_BYTES};

pub const SNAPSHOT_HEADER_BYTES: usize = 9;
pub const SNAPSHOT_ENTRY_BYTES: usize = 2 + 4 + POSE_BYTES;
const MAX_ENTRIES: usize = (MAX_DATAGRAM - HEADER_LEN - SNAPSHOT_HEADER_BYTES) / SNAPSHOT_ENTRY_BYTES;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapshotEntry {
    pub net: u16,
    pub time: u32,
    pub pose: Pose,
}

impl SnapshotEntry {
    fn decode(bytes: &[u8]) -> Self {
        let net = u16::from_le_bytes([bytes[0], bytes[1]]);
        let time = u32::from_le_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]);
        let mut reader = Reader::new(&bytes[6..]);
        let pose = Pose::decode_from(&mut reader).expect("snapshot entry length is validated");
        SnapshotEntry { net, time, pose }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SnapshotView<'a> {
    tick: u32,
    base_seq: u32,
    count: usize,
    entries: &'a [u8],
}

impl<'a> SnapshotView<'a> {
    pub fn parse_frame(frame: Frame<'a>) -> Result<Self, WireError> {
        Self::parse_payload(expect_kind(frame, Kind::Snapshot)?)
    }

    pub fn parse_payload(payload: &'a [u8]) -> Result<Self, WireError> {
        if payload.len() < SNAPSHOT_HEADER_BYTES {
            return Err(WireError::Truncated);
        }
        let tick = u32::from_le_bytes(payload[0..4].try_into().map_err(|_| WireError::Truncated)?);
        let base_seq = u32::from_le_bytes(payload[4..8].try_into().map_err(|_| WireError::Truncated)?);
        let count = payload[8] as usize;
        if count > MAX_ENTRIES {
            return Err(WireError::PayloadTooLarge);
        }
        let expected = SNAPSHOT_HEADER_BYTES
            .checked_add(count.checked_mul(SNAPSHOT_ENTRY_BYTES).ok_or(WireError::PayloadTooLarge)?)
            .ok_or(WireError::PayloadTooLarge)?;
        if payload.len() < expected {
            return Err(WireError::Truncated);
        }
        if payload.len() > expected {
            return Err(WireError::TrailingBytes);
        }
        Ok(SnapshotView { tick, base_seq, count, entries: &payload[SNAPSHOT_HEADER_BYTES..] })
    }

    pub fn tick(&self) -> u32 {
        self.tick
    }

    pub fn base_seq(&self) -> u32 {
        self.base_seq
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn get(&self, index: usize) -> Option<SnapshotEntry> {
        if index >= self.count {
            return None;
        }
        let start = index * SNAPSHOT_ENTRY_BYTES;
        Some(SnapshotEntry::decode(&self.entries[start..start + SNAPSHOT_ENTRY_BYTES]))
    }

    pub fn iter(&self) -> SnapshotIter<'a> {
        SnapshotIter { entries: self.entries, index: 0, count: self.count }
    }
}

pub struct SnapshotIter<'a> {
    entries: &'a [u8],
    index: usize,
    count: usize,
}

impl<'a> Iterator for SnapshotIter<'a> {
    type Item = SnapshotEntry;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.count {
            return None;
        }
        let start = self.index * SNAPSHOT_ENTRY_BYTES;
        self.index += 1;
        Some(SnapshotEntry::decode(&self.entries[start..start + SNAPSHOT_ENTRY_BYTES]))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.count - self.index;
        (remaining, Some(remaining))
    }
}

impl ExactSizeIterator for SnapshotIter<'_> {}

pub fn encode_snapshot(tick: u32, base_seq: u32, entries: &[SnapshotEntry], out: &mut Vec<u8>) -> Result<(), WireError> {
    if entries.len() > MAX_ENTRIES {
        return Err(WireError::PayloadTooLarge);
    }
    let start = out.len();
    begin(Kind::Snapshot, out);
    write_u32(out, tick);
    write_u32(out, base_seq);
    write_u8(out, entries.len() as u8);
    let result = (|| {
        for entry in entries {
            write_u16(out, entry.net);
            write_u32(out, entry.time);
            entry.pose.write_validated(out)?;
        }
        Ok(())
    })();
    finish(out, start, result)
}

pub fn max_entries_per_datagram() -> usize {
    MAX_ENTRIES
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(x: f32) -> Pose {
        Pose {
            pos: [x, -x, 25.0],
            heading: 1.0,
            vel: [x, 0.0, 0.0],
            flags: 2,
            rot: [0.1, -0.1],
        }
    }

    #[test]
    fn empty_snapshot_roundtrip() {
        let mut buf = Vec::new();
        encode_snapshot(10, 3, &[], &mut buf).unwrap();
        assert_eq!(buf.len(), 4 + SNAPSHOT_HEADER_BYTES);
        let view = SnapshotView::parse_frame(Frame::parse(&buf).unwrap()).unwrap();
        assert_eq!(view.tick(), 10);
        assert_eq!(view.base_seq(), 3);
        assert!(view.is_empty());
        assert_eq!(view.iter().count(), 0);
    }

    #[test]
    fn snapshot_entries_decode_zero_copy() {
        let entries = vec![
            SnapshotEntry { net: 1, time: 100, pose: pose(1.5) },
            SnapshotEntry { net: 2, time: 101, pose: pose(2.5) },
            SnapshotEntry { net: 3, time: 102, pose: pose(3.5) },
        ];
        let mut buf = Vec::new();
        encode_snapshot(55, 9, &entries, &mut buf).unwrap();
        assert_eq!(buf.len(), 4 + SNAPSHOT_HEADER_BYTES + 3 * SNAPSHOT_ENTRY_BYTES);
        let frame = Frame::parse(&buf).unwrap();
        let view = SnapshotView::parse_frame(frame).unwrap();
        assert_eq!(view.len(), 3);
        assert_eq!(view.get(0).unwrap().net, 1);
        assert_eq!(view.get(2).unwrap().net, 3);
        assert!(view.get(3).is_none());
        let items: Vec<_> = view.iter().collect();
        assert_eq!(items.len(), 3);
        for (decoded, original) in items.iter().zip(entries.iter()) {
            assert_eq!(decoded.net, original.net);
            assert_eq!(decoded.time, original.time);
            assert_eq!(decoded.pose.pos, original.pose.pos);
            assert_eq!(decoded.pose.flags, original.pose.flags);
        }
    }

    #[test]
    fn snapshot_truncation_and_overflow_rejected() {
        let entries = vec![SnapshotEntry { net: 1, time: 1, pose: pose(1.0) }];
        let mut buf = Vec::new();
        encode_snapshot(1, 0, &entries, &mut buf).unwrap();
        let frame = Frame::parse(&buf).unwrap();
        let payload = frame.payload;
        assert_eq!(SnapshotView::parse_payload(&payload[..payload.len() - 1]).unwrap_err(), WireError::Truncated);
        let mut extra = payload.to_vec();
        extra.push(0);
        assert_eq!(SnapshotView::parse_payload(&extra).unwrap_err(), WireError::TrailingBytes);
        let mut bad_count = payload.to_vec();
        bad_count[8] = 255;
        assert_eq!(SnapshotView::parse_payload(&bad_count).unwrap_err(), WireError::PayloadTooLarge);
    }

    #[test]
    fn snapshot_budget_is_enforced() {
        let entries = vec![SnapshotEntry { net: 1, time: 1, pose: pose(1.0) }; max_entries_per_datagram() + 1];
        let mut buf = Vec::new();
        assert_eq!(encode_snapshot(1, 0, &entries, &mut buf), Err(WireError::PayloadTooLarge));
        assert!(buf.is_empty());
        let allowed = vec![SnapshotEntry { net: 1, time: 1, pose: pose(1.0) }; max_entries_per_datagram()];
        encode_snapshot(1, 0, &allowed, &mut buf).unwrap();
        assert!(buf.len() <= MAX_DATAGRAM);
    }
}
