use crate::codec::{write_u16, write_u32, write_u8, Reader};
use crate::error::WireError;
use crate::pose::{Pose, POSE_BYTES};

pub const ITEM_ENTITY: u8 = 1;
pub const ITEM_PLAYER_BASELINE: u8 = 2;
pub const ITEM_GONE: u8 = 3;
pub const ITEM_NODE: u8 = 4;
pub const ITEM_EVENT: u8 = 5;
pub const ITEM_CLAIM: u8 = 6;
pub const ITEM_BLOB: u8 = 7;
pub const MAX_ITEM_DATA: usize = 200;

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Entity { net: u16, owner: u16, kind: u8, local: u16 },
    PlayerBaseline { net: u16, time: u32, pose: Pose },
    Gone { net: u16 },
    Node { net: u16, node: u8, version: u16, data: Vec<u8> },
    Event { net: u16, time: u32, event: u8, data: Vec<u8> },
    Claim { local: u16, kind: u8 },
    Blob { kind: u8, more: bool, data: Vec<u8> },
}

fn pose_is_valid(pose: &Pose) -> bool {
    pose.pos.iter().all(|v| v.is_finite())
        && pose.heading.is_finite()
        && pose.rot.iter().all(|v| v.is_finite())
}

fn read_data(reader: &mut Reader<'_>) -> Result<Vec<u8>, WireError> {
    let len = reader.u8()? as usize;
    if len > MAX_ITEM_DATA {
        return Err(WireError::InvalidValue);
    }
    Ok(reader.take(len)?.to_vec())
}

fn write_data(out: &mut Vec<u8>, data: &[u8]) {
    write_u8(out, data.len() as u8);
    out.extend_from_slice(data);
}

impl Item {
    pub fn encoded_len(&self) -> usize {
        match self {
            Item::Entity { .. } => 8,
            Item::PlayerBaseline { .. } => 1 + 2 + 4 + POSE_BYTES,
            Item::Gone { .. } => 3,
            Item::Node { data, .. } => 7 + data.len(),
            Item::Event { data, .. } => 9 + data.len(),
            Item::Claim { .. } => 4,
            Item::Blob { data, .. } => 4 + data.len(),
        }
    }

    pub fn encode_into(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        match self {
            Item::PlayerBaseline { pose, .. } if !pose_is_valid(pose) => return Err(WireError::InvalidValue),
            Item::Node { data, .. } | Item::Event { data, .. } | Item::Blob { data, .. } if data.len() > MAX_ITEM_DATA => {
                return Err(WireError::InvalidValue);
            }
            _ => {}
        }
        match self {
            Item::Entity { net, owner, kind, local } => {
                write_u8(out, ITEM_ENTITY);
                write_u16(out, *net);
                write_u16(out, *owner);
                write_u8(out, *kind);
                write_u16(out, *local);
            }
            Item::PlayerBaseline { net, time, pose } => {
                write_u8(out, ITEM_PLAYER_BASELINE);
                write_u16(out, *net);
                write_u32(out, *time);
                pose.write_validated(out)?;
            }
            Item::Gone { net } => {
                write_u8(out, ITEM_GONE);
                write_u16(out, *net);
            }
            Item::Node { net, node, version, data } => {
                write_u8(out, ITEM_NODE);
                write_u16(out, *net);
                write_u8(out, *node);
                write_u16(out, *version);
                write_data(out, data);
            }
            Item::Event { net, time, event, data } => {
                write_u8(out, ITEM_EVENT);
                write_u16(out, *net);
                write_u32(out, *time);
                write_u8(out, *event);
                write_data(out, data);
            }
            Item::Claim { local, kind } => {
                write_u8(out, ITEM_CLAIM);
                write_u16(out, *local);
                write_u8(out, *kind);
            }
            Item::Blob { kind, more, data } => {
                write_u8(out, ITEM_BLOB);
                write_u8(out, *kind);
                write_u8(out, u8::from(*more));
                write_data(out, data);
            }
        }
        Ok(())
    }

    pub fn decode_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        match reader.u8()? {
            ITEM_ENTITY => Ok(Item::Entity { net: reader.u16()?, owner: reader.u16()?, kind: reader.u8()?, local: reader.u16()? }),
            ITEM_PLAYER_BASELINE => {
                let net = reader.u16()?;
                let time = reader.u32()?;
                let pose = Pose::decode_from(reader)?;
                Ok(Item::PlayerBaseline { net, time, pose })
            }
            ITEM_GONE => Ok(Item::Gone { net: reader.u16()? }),
            ITEM_NODE => {
                let net = reader.u16()?;
                let node = reader.u8()?;
                let version = reader.u16()?;
                let data = read_data(reader)?;
                Ok(Item::Node { net, node, version, data })
            }
            ITEM_EVENT => {
                let net = reader.u16()?;
                let time = reader.u32()?;
                let event = reader.u8()?;
                let data = read_data(reader)?;
                Ok(Item::Event { net, time, event, data })
            }
            ITEM_CLAIM => Ok(Item::Claim { local: reader.u16()?, kind: reader.u8()? }),
            ITEM_BLOB => {
                let kind = reader.u8()?;
                let more = match reader.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(WireError::InvalidValue),
                };
                let data = read_data(reader)?;
                Ok(Item::Blob { kind, more, data })
            }
            _ => Err(WireError::InvalidValue),
        }
    }

    pub fn from_legacy(item: &vimp_proto::Item) -> Self {
        match item {
            vimp_proto::Item::Entity { net, owner, kind, local } => {
                Item::Entity { net: *net, owner: *owner, kind: *kind, local: *local }
            }
            vimp_proto::Item::PlayerBaseline { net, t, pose } => {
                Item::PlayerBaseline { net: *net, time: *t, pose: Pose::from_legacy(pose) }
            }
            vimp_proto::Item::Gone { net } => Item::Gone { net: *net },
            vimp_proto::Item::Node { net, node, version, data } => {
                Item::Node { net: *net, node: *node, version: *version, data: data.clone() }
            }
            vimp_proto::Item::Event { net, t, event, data } => {
                Item::Event { net: *net, time: *t, event: *event, data: data.clone() }
            }
            vimp_proto::Item::Claim { local, kind } => Item::Claim { local: *local, kind: *kind },
            vimp_proto::Item::Blob { kind, more, data } => {
                Item::Blob { kind: *kind, more: *more, data: data.clone() }
            }
        }
    }

    pub fn to_legacy(&self) -> vimp_proto::Item {
        match self {
            Item::Entity { net, owner, kind, local } => {
                vimp_proto::Item::Entity { net: *net, owner: *owner, kind: *kind, local: *local }
            }
            Item::PlayerBaseline { net, time, pose } => {
                vimp_proto::Item::PlayerBaseline { net: *net, t: *time, pose: pose.to_legacy() }
            }
            Item::Gone { net } => vimp_proto::Item::Gone { net: *net },
            Item::Node { net, node, version, data } => {
                vimp_proto::Item::Node { net: *net, node: *node, version: *version, data: data.clone() }
            }
            Item::Event { net, time, event, data } => {
                vimp_proto::Item::Event { net: *net, t: *time, event: *event, data: data.clone() }
            }
            Item::Claim { local, kind } => vimp_proto::Item::Claim { local: *local, kind: *kind },
            Item::Blob { kind, more, data } => {
                vimp_proto::Item::Blob { kind: *kind, more: *more, data: data.clone() }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::write_u8;

    fn pose() -> Pose {
        Pose { pos: [12.5, -3.25, 80.0], heading: std::f32::consts::TAU / 64.0, vel: [2.0, -1.5, 0.5], flags: 7, rot: [0.25, -0.5] }
    }

    fn samples() -> Vec<Item> {
        vec![
            Item::Entity { net: 7, owner: 3, kind: 2, local: 9 },
            Item::PlayerBaseline { net: 7, time: 5555, pose: pose() },
            Item::Gone { net: 7 },
            Item::Node { net: 7, node: 4, version: 12, data: vec![1, 2, 3, 4] },
            Item::Event { net: 7, time: 9999, event: 5, data: (0..MAX_ITEM_DATA as u8).collect() },
            Item::Claim { local: 9, kind: 2 },
            Item::Blob { kind: 8, more: true, data: vec![0xAA, 0xBB] },
            Item::Blob { kind: 8, more: false, data: Vec::new() },
        ]
    }

    #[test]
    fn every_item_roundtrips_and_reports_its_length() {
        for item in samples() {
            let mut buf = Vec::new();
            item.encode_into(&mut buf).unwrap();
            assert_eq!(buf.len(), item.encoded_len());
            let mut reader = Reader::new(&buf);
            let decoded = Item::decode_from(&mut reader).unwrap();
            reader.finish().unwrap();
            assert_eq!(decoded, item);
        }
    }

    #[test]
    fn legacy_conversion_roundtrips_and_converts_heading() {
        let legacy = vimp_proto::Pose { pos: [5.0, 6.0, 7.0], heading: 90.0, vel: [1.0, 2.0, 3.0], flags: 4, rot: [0.1, -0.2], spin: None };
        let original = vimp_proto::Item::PlayerBaseline { net: 4, t: 321, pose: legacy };
        let wire = Item::from_legacy(&original);
        let Item::PlayerBaseline { net: 4, time: 321, pose } = &wire else { panic!("wrong variant") };
        assert!((pose.heading - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        let back = wire.to_legacy();
        let vimp_proto::Item::PlayerBaseline { net, t, pose } = back else { panic!("wrong variant") };
        assert_eq!((net, t), (4, 321));
        assert!((pose.heading - 90.0).abs() < 1e-4);
        assert_eq!(pose.pos, legacy.pos);
        assert_eq!(pose.flags, legacy.flags);
        let others = [
            vimp_proto::Item::Entity { net: 1, owner: 2, kind: 3, local: 4 },
            vimp_proto::Item::Gone { net: 5 },
            vimp_proto::Item::Node { net: 6, node: 7, version: 8, data: vec![9] },
            vimp_proto::Item::Event { net: 10, t: 11, event: 12, data: vec![13] },
            vimp_proto::Item::Claim { local: 14, kind: 15 },
            vimp_proto::Item::Blob { kind: 16, more: true, data: vec![17] },
        ];
        for item in &others {
            assert_eq!(&Item::from_legacy(item).to_legacy(), item);
        }
    }

    #[test]
    fn oversized_data_and_bad_poses_are_rejected_without_writing() {
        let too_long = Item::Node { net: 1, node: 2, version: 3, data: vec![0; MAX_ITEM_DATA + 1] };
        let mut buf = Vec::new();
        assert_eq!(too_long.encode_into(&mut buf), Err(WireError::InvalidValue));
        assert!(buf.is_empty());
        let too_long = Item::Blob { kind: 1, more: false, data: vec![0; MAX_ITEM_DATA + 1] };
        assert_eq!(too_long.encode_into(&mut buf), Err(WireError::InvalidValue));
        assert!(buf.is_empty());
        let mut bad_pose = pose();
        bad_pose.pos[2] = f32::NAN;
        let bad = Item::PlayerBaseline { net: 1, time: 2, pose: bad_pose };
        assert_eq!(bad.encode_into(&mut buf), Err(WireError::InvalidValue));
        assert!(buf.is_empty());
        let mut bad_rot = pose();
        bad_rot.rot[1] = f32::INFINITY;
        let bad = Item::PlayerBaseline { net: 1, time: 2, pose: bad_rot };
        assert_eq!(bad.encode_into(&mut buf), Err(WireError::InvalidValue));
        assert!(buf.is_empty());
    }

    #[test]
    fn malformed_items_are_rejected() {
        let mut buf = vec![99];
        let mut reader = Reader::new(&buf);
        assert_eq!(Item::decode_from(&mut reader), Err(WireError::InvalidValue));
        buf = vec![ITEM_BLOB, 1, 2];
        let mut reader = Reader::new(&buf);
        assert_eq!(Item::decode_from(&mut reader), Err(WireError::InvalidValue));
        buf = vec![ITEM_NODE, 1, 0, 2, 0];
        write_u8(&mut buf, 0);
        let mut reader = Reader::new(&buf);
        assert_eq!(Item::decode_from(&mut reader), Err(WireError::Truncated));
        buf = vec![ITEM_BLOB, 1, 0];
        write_u8(&mut buf, (MAX_ITEM_DATA + 1) as u8);
        buf.extend(std::iter::repeat_n(0u8, MAX_ITEM_DATA + 1));
        let mut reader = Reader::new(&buf);
        assert_eq!(Item::decode_from(&mut reader), Err(WireError::InvalidValue));
        let mut reader = Reader::new(&[ITEM_ENTITY, 1]);
        assert_eq!(Item::decode_from(&mut reader), Err(WireError::Truncated));
    }
}
