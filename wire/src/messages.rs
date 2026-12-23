use crate::codec::{write_f32, write_i32, write_str_u16, write_str_u8, write_u16, write_u32, write_u64, write_u8, Reader};
use crate::error::WireError;
use crate::frame::{begin, expect_kind, finish, Frame, Kind};
use crate::item::Item;
use crate::pose::Pose;

pub const FEATURE_QUANTIZED_POSE: u32 = 1 << 0;
pub const FEATURE_SNAPSHOT_V3: u32 = 1 << 1;
pub const FEATURE_GAMEPLAY_V3: u32 = 1 << 2;
pub const KNOWN_FEATURES: u32 = FEATURE_QUANTIZED_POSE | FEATURE_SNAPSHOT_V3 | FEATURE_GAMEPLAY_V3;
pub const MAX_SERVER_NAME: usize = 128;
pub const MAX_REFUSE: usize = 512;
pub const MAX_RELIABLE_ITEMS: usize = 255;
pub const MAX_VOICE_TARGETS: usize = 64;
pub const MAX_VOICE_DATA: usize = 200;
pub const MAX_GLOBAL_BLIPS_PER_PACKET: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ready {
    pub session: u64,
    pub features: u32,
}

impl Ready {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let start = out.len();
        begin(Kind::Ready, out);
        write_u16(out, crate::frame::PROTOCOL_VERSION);
        write_u64(out, self.session);
        write_u32(out, self.features);
        finish(out, start, Ok(()))
    }

    pub fn decode_frame(frame: Frame<'_>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::Ready)?;
        let mut r = Reader::new(payload);
        let version = r.u16()?;
        if version != crate::frame::PROTOCOL_VERSION {
            return Err(WireError::UnsupportedVersion(version));
        }
        let session = r.u64()?;
        let features = r.u32()?;
        r.finish()?;
        Ok(Ready { session, features })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadyAck {
    pub version: u16,
    pub player_id: u16,
    pub tick_hz: u16,
    pub server_ms: u64,
    pub session: u64,
    pub features: u32,
}

impl ReadyAck {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        if self.tick_hz == 0 {
            return Err(WireError::InvalidValue);
        }
        let start = out.len();
        begin(Kind::ReadyAck, out);
        write_u16(out, self.version);
        write_u16(out, self.player_id);
        write_u16(out, self.tick_hz);
        write_u64(out, self.server_ms);
        write_u64(out, self.session);
        write_u32(out, self.features);
        finish(out, start, Ok(()))
    }

    pub fn decode_frame(frame: Frame<'_>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::ReadyAck)?;
        let mut r = Reader::new(payload);
        let version = r.u16()?;
        if version != crate::frame::PROTOCOL_VERSION {
            return Err(WireError::UnsupportedVersion(version));
        }
        let value = ReadyAck {
            version,
            player_id: r.u16()?,
            tick_hz: r.u16()?,
            server_ms: r.u64()?,
            session: r.u64()?,
            features: r.u32()?,
        };
        if value.tick_hz == 0 {
            return Err(WireError::InvalidValue);
        }
        r.finish()?;
        Ok(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ping {
    pub client_ms: u64,
}

impl Ping {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let start = out.len();
        begin(Kind::Ping, out);
        write_u64(out, self.client_ms);
        finish(out, start, Ok(()))
    }
}

impl Ping {
    pub fn decode_frame(frame: Frame<'_>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::Ping)?;
        let mut r = Reader::new(payload);
        let value = Ping { client_ms: r.u64()? };
        r.finish()?;
        Ok(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pong {
    pub client_ms: u64,
    pub server_ms: u64,
}

impl Pong {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let start = out.len();
        begin(Kind::Pong, out);
        write_u64(out, self.client_ms);
        write_u64(out, self.server_ms);
        finish(out, start, Ok(()))
    }
}

impl Pong {
    pub fn decode_frame(frame: Frame<'_>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::Pong)?;
        let mut r = Reader::new(payload);
        let value = Pong { client_ms: r.u64()?, server_ms: r.u64()? };
        r.finish()?;
        Ok(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bye;

impl Bye {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let start = out.len();
        begin(Kind::Bye, out);
        finish(out, start, Ok(()))
    }

    pub fn decode_frame(frame: Frame<'_>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::Bye)?;
        if !payload.is_empty() {
            return Err(WireError::TrailingBytes);
        }
        Ok(Bye)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    pub net: u16,
    pub seq: u32,
    pub time: u32,
    pub pose: Pose,
}

impl Move {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let start = out.len();
        begin(Kind::Move, out);
        write_u16(out, self.net);
        write_u32(out, self.seq);
        write_u32(out, self.time);
        let result = self.pose.write_validated(out);
        finish(out, start, result)
    }
}

impl Move {
    pub fn decode_frame(frame: Frame<'_>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::Move)?;
        let mut r = Reader::new(payload);
        let value = Move { net: r.u16()?, seq: r.u32()?, time: r.u32()?, pose: Pose::decode_from(&mut r)? };
        r.finish()?;
        Ok(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ack {
    pub upto: u32,
    pub mask: u32,
}

impl Ack {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let start = out.len();
        begin(Kind::Ack, out);
        write_u32(out, self.upto);
        write_u32(out, self.mask);
        finish(out, start, Ok(()))
    }
}

impl Ack {
    pub fn decode_frame(frame: Frame<'_>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::Ack)?;
        let mut r = Reader::new(payload);
        let value = Ack { upto: r.u32()?, mask: r.u32()? };
        r.finish()?;
        Ok(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Info {
    pub client_ms: u64,
}

impl Info {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let start = out.len();
        begin(Kind::Info, out);
        write_u64(out, self.client_ms);
        finish(out, start, Ok(()))
    }
}

impl Info {
    pub fn decode_frame(frame: Frame<'_>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::Info)?;
        let mut r = Reader::new(payload);
        let value = Info { client_ms: r.u64()? };
        r.finish()?;
        Ok(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InfoReply<'a> {
    pub client_ms: u64,
    pub players: u8,
    pub max_players: u8,
    pub version: u16,
    pub name: &'a str,
}

impl<'a> InfoReply<'a> {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let start = out.len();
        begin(Kind::InfoReply, out);
        write_u64(out, self.client_ms);
        write_u8(out, self.players);
        write_u8(out, self.max_players);
        write_u16(out, self.version);
        let result = write_str_u8(out, self.name, MAX_SERVER_NAME);
        finish(out, start, result)
    }

    pub fn decode_frame(frame: Frame<'a>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::InfoReply)?;
        let mut r = Reader::new(payload);
        let client_ms = r.u64()?;
        let players = r.u8()?;
        let max_players = r.u8()?;
        let version = r.u16()?;
        let name = r.str_u8(MAX_SERVER_NAME)?;
        r.finish()?;
        Ok(InfoReply { client_ms, players, max_players, version, name })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refuse<'a> {
    pub reason: &'a str,
}

impl<'a> Refuse<'a> {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let start = out.len();
        begin(Kind::Refuse, out);
        let result = write_str_u16(out, self.reason, MAX_REFUSE);
        finish(out, start, result)
    }

    pub fn decode_frame(frame: Frame<'a>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::Refuse)?;
        let mut r = Reader::new(payload);
        let reason = r.str_u16(MAX_REFUSE)?;
        r.finish()?;
        Ok(Refuse { reason })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reliable {
    pub ack_upto: u32,
    pub ack_mask: u32,
    pub items: Vec<(u32, Item)>,
}

impl Reliable {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        if self.items.is_empty() || self.items.len() > MAX_RELIABLE_ITEMS {
            return Err(WireError::InvalidValue);
        }
        let start = out.len();
        begin(Kind::Reliable, out);
        write_u32(out, self.ack_upto);
        write_u32(out, self.ack_mask);
        write_u8(out, self.items.len() as u8);
        let mut result = Ok(());
        for (seq, item) in &self.items {
            write_u32(out, *seq);
            if let Err(err) = item.encode_into(out) {
                result = Err(err);
                break;
            }
        }
        finish(out, start, result)
    }

    pub fn decode_frame(frame: Frame<'_>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::Reliable)?;
        let mut r = Reader::new(payload);
        let ack_upto = r.u32()?;
        let ack_mask = r.u32()?;
        let count = r.u8()? as usize;
        if count == 0 {
            return Err(WireError::InvalidValue);
        }
        let mut items = Vec::with_capacity(count);
        for _ in 0..count {
            let seq = r.u32()?;
            let item = Item::decode_from(&mut r)?;
            items.push((seq, item));
        }
        r.finish()?;
        Ok(Reliable { ack_upto, ack_mask, items })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceState {
    pub channel: i32,
    pub listens: Vec<i32>,
}

impl VoiceState {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        if self.listens.len() > MAX_VOICE_TARGETS {
            return Err(WireError::InvalidValue);
        }
        let start = out.len();
        begin(Kind::VoiceState, out);
        write_i32(out, self.channel);
        write_u8(out, self.listens.len() as u8);
        for &channel in &self.listens {
            write_i32(out, channel);
        }
        finish(out, start, Ok(()))
    }

    pub fn decode_frame(frame: Frame<'_>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::VoiceState)?;
        let mut r = Reader::new(payload);
        let channel = r.i32()?;
        let count = r.u8()? as usize;
        if count > MAX_VOICE_TARGETS {
            return Err(WireError::InvalidValue);
        }
        let mut listens = Vec::with_capacity(count);
        for _ in 0..count {
            listens.push(r.i32()?);
        }
        r.finish()?;
        Ok(VoiceState { channel, listens })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Voice {
    pub seq: u16,
    pub flags: u8,
    pub range: f32,
    pub channels: Vec<i32>,
    pub players: Vec<u16>,
    pub data: Vec<u8>,
}

impl Voice {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        if self.channels.len() > MAX_VOICE_TARGETS || self.players.len() > MAX_VOICE_TARGETS || self.data.len() > MAX_VOICE_DATA {
            return Err(WireError::InvalidValue);
        }
        let start = out.len();
        begin(Kind::Voice, out);
        write_u16(out, self.seq);
        write_u8(out, self.flags);
        let result = write_f32(out, self.range);
        if result.is_ok() {
            write_u8(out, self.channels.len() as u8);
            for &channel in &self.channels {
                write_i32(out, channel);
            }
            write_u8(out, self.players.len() as u8);
            for &player in &self.players {
                write_u16(out, player);
            }
            write_u8(out, self.data.len() as u8);
            out.extend_from_slice(&self.data);
        }
        finish(out, start, result)
    }

    pub fn decode_frame(frame: Frame<'_>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::Voice)?;
        let mut r = Reader::new(payload);
        let seq = r.u16()?;
        let flags = r.u8()?;
        let range = r.f32()?;
        let channel_count = r.u8()? as usize;
        if channel_count > MAX_VOICE_TARGETS {
            return Err(WireError::InvalidValue);
        }
        let mut channels = Vec::with_capacity(channel_count);
        for _ in 0..channel_count {
            channels.push(r.i32()?);
        }
        let player_count = r.u8()? as usize;
        if player_count > MAX_VOICE_TARGETS {
            return Err(WireError::InvalidValue);
        }
        let mut players = Vec::with_capacity(player_count);
        for _ in 0..player_count {
            players.push(r.u16()?);
        }
        let data_len = r.u8()? as usize;
        if data_len > MAX_VOICE_DATA {
            return Err(WireError::InvalidValue);
        }
        let data = r.take(data_len)?.to_vec();
        r.finish()?;
        Ok(Voice { seq, flags, range, channels, players, data })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceFrom {
    pub from: u16,
    pub seq: u16,
    pub range: f32,
    pub data: Vec<u8>,
}

impl VoiceFrom {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        if self.data.len() > MAX_VOICE_DATA {
            return Err(WireError::InvalidValue);
        }
        let start = out.len();
        begin(Kind::VoiceFrom, out);
        write_u16(out, self.from);
        write_u16(out, self.seq);
        let result = write_f32(out, self.range);
        if result.is_ok() {
            write_u8(out, self.data.len() as u8);
            out.extend_from_slice(&self.data);
        }
        finish(out, start, result)
    }

    pub fn decode_frame(frame: Frame<'_>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::VoiceFrom)?;
        let mut r = Reader::new(payload);
        let from = r.u16()?;
        let seq = r.u16()?;
        let range = r.f32()?;
        let data_len = r.u8()? as usize;
        if data_len > MAX_VOICE_DATA {
            return Err(WireError::InvalidValue);
        }
        let data = r.take(data_len)?.to_vec();
        r.finish()?;
        Ok(VoiceFrom { from, seq, range, data })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceAck {
    pub seq: u16,
    pub heard_by: u16,
    pub flags: u8,
}

impl VoiceAck {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let start = out.len();
        begin(Kind::VoiceAck, out);
        write_u16(out, self.seq);
        write_u16(out, self.heard_by);
        write_u8(out, self.flags);
        finish(out, start, Ok(()))
    }

    pub fn decode_frame(frame: Frame<'_>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::VoiceAck)?;
        let mut r = Reader::new(payload);
        let value = VoiceAck { seq: r.u16()?, heard_by: r.u16()?, flags: r.u8()? };
        r.finish()?;
        Ok(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlobalBlips {
    pub seq: u32,
    pub part: u8,
    pub parts: u8,
    pub players: Vec<(u16, [f32; 3])>,
}

impl GlobalBlips {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        if self.parts == 0 || self.part >= self.parts || self.players.len() > MAX_GLOBAL_BLIPS_PER_PACKET {
            return Err(WireError::InvalidValue);
        }
        let start = out.len();
        begin(Kind::GlobalBlips, out);
        write_u32(out, self.seq);
        write_u8(out, self.part);
        write_u8(out, self.parts);
        write_u8(out, self.players.len() as u8);
        let mut result = Ok(());
        for (net, pos) in &self.players {
            write_u16(out, *net);
            for value in pos {
                if let Err(err) = write_f32(out, *value) {
                    result = Err(err);
                    break;
                }
            }
            if result.is_err() {
                break;
            }
        }
        finish(out, start, result)
    }

    pub fn decode_frame(frame: Frame<'_>) -> Result<Self, WireError> {
        let payload = expect_kind(frame, Kind::GlobalBlips)?;
        let mut r = Reader::new(payload);
        let seq = r.u32()?;
        let part = r.u8()?;
        let parts = r.u8()?;
        let count = r.u8()? as usize;
        if parts == 0 || part >= parts || count > MAX_GLOBAL_BLIPS_PER_PACKET {
            return Err(WireError::InvalidValue);
        }
        let mut players = Vec::with_capacity(count);
        for _ in 0..count {
            let net = r.u16()?;
            let pos = [r.f32()?, r.f32()?, r.f32()?];
            players.push((net, pos));
        }
        r.finish()?;
        Ok(GlobalBlips { seq, part, parts, players })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::PROTOCOL_VERSION;
    use crate::pose::POSE_BYTES;

    fn sample_pose() -> Pose {
        Pose {
            pos: [1.0, 2.0, 3.0],
            heading: 0.5,
            vel: [1.0, 0.0, -1.0],
            flags: 1,
            rot: [0.0, 0.0],
        }
    }

    #[test]
    fn ready_roundtrip() {
        let msg = Ready { session: 0x1122334455667788, features: KNOWN_FEATURES };
        let mut buf = Vec::new();
        msg.encode(&mut buf).unwrap();
        assert_eq!(buf.len(), 18);
        let frame = Frame::parse(&buf).unwrap();
        assert_eq!(Ready::decode_frame(frame).unwrap(), msg);
    }

    #[test]
    fn ready_rejects_wrong_protocol_version() {
        let mut buf = Vec::new();
        begin(Kind::Ready, &mut buf);
        write_u16(&mut buf, 2);
        write_u64(&mut buf, 1);
        write_u32(&mut buf, 0);
        let frame = Frame::parse(&buf).unwrap();
        assert_eq!(Ready::decode_frame(frame), Err(WireError::UnsupportedVersion(2)));
    }

    #[test]
    fn ready_ack_roundtrip() {
        let msg = ReadyAck {
            version: PROTOCOL_VERSION,
            player_id: 7,
            tick_hz: 60,
            server_ms: 123456,
            session: 99,
            features: KNOWN_FEATURES,
        };
        let mut buf = Vec::new();
        msg.encode(&mut buf).unwrap();
        assert_eq!(buf.len(), 30);
        assert_eq!(ReadyAck::decode_frame(Frame::parse(&buf).unwrap()).unwrap(), msg);
    }

    #[test]
    fn ready_ack_rejects_wrong_version_and_zero_tick() {
        let mut buf = Vec::new();
        begin(Kind::ReadyAck, &mut buf);
        write_u16(&mut buf, 2);
        write_u16(&mut buf, 1);
        write_u16(&mut buf, 60);
        write_u64(&mut buf, 0);
        write_u64(&mut buf, 0);
        write_u32(&mut buf, 0);
        let frame = Frame::parse(&buf).unwrap();
        assert_eq!(ReadyAck::decode_frame(frame), Err(WireError::UnsupportedVersion(2)));
        let mut bad = ReadyAck {
            version: PROTOCOL_VERSION,
            player_id: 1,
            tick_hz: 0,
            server_ms: 0,
            session: 0,
            features: 0,
        };
        let mut out = Vec::new();
        assert_eq!(bad.encode(&mut out), Err(WireError::InvalidValue));
        assert!(out.is_empty());
        bad.tick_hz = 20;
        bad.encode(&mut out).unwrap();
        out[4..6].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
        out[8..10].copy_from_slice(&0u16.to_le_bytes());
        assert_eq!(ReadyAck::decode_frame(Frame::parse(&out).unwrap()), Err(WireError::InvalidValue));
    }

    #[test]
    fn ping_pong_roundtrip() {
        let ping = Ping { client_ms: 42 };
        let mut buf = Vec::new();
        ping.encode(&mut buf).unwrap();
        assert_eq!(Ping::decode_frame(Frame::parse(&buf).unwrap()).unwrap(), ping);
        let pong = Pong { client_ms: 42, server_ms: 9000 };
        buf.clear();
        pong.encode(&mut buf).unwrap();
        assert_eq!(Pong::decode_frame(Frame::parse(&buf).unwrap()).unwrap(), pong);
    }

    #[test]
    fn move_roundtrip_and_size() {
        let msg = Move { net: 5, seq: 100, time: 1234, pose: sample_pose() };
        let mut buf = Vec::new();
        msg.encode(&mut buf).unwrap();
        assert_eq!(buf.len(), 4 + 2 + 4 + 4 + POSE_BYTES);
        let decoded = Move::decode_frame(Frame::parse(&buf).unwrap()).unwrap();
        assert_eq!(decoded.net, msg.net);
        assert_eq!(decoded.seq, msg.seq);
        assert_eq!(decoded.time, msg.time);
        assert_eq!(decoded.pose.pos, msg.pose.pos);
    }

    #[test]
    fn strings_and_limits() {
        let msg = InfoReply {
            client_ms: 3,
            players: 10,
            max_players: 64,
            version: 0x0308,
            name: "Test Server",
        };
        let mut buf = Vec::new();
        msg.encode(&mut buf).unwrap();
        assert_eq!(InfoReply::decode_frame(Frame::parse(&buf).unwrap()).unwrap(), msg);
        let refuse = Refuse { reason: "server full" };
        buf.clear();
        refuse.encode(&mut buf).unwrap();
        assert_eq!(Refuse::decode_frame(Frame::parse(&buf).unwrap()).unwrap(), refuse);
        let huge = "x".repeat(MAX_REFUSE + 1);
        buf.clear();
        assert_eq!(Refuse { reason: &huge }.encode(&mut buf), Err(WireError::InvalidValue));
        assert!(buf.is_empty());
    }

    #[test]
    fn frame_rejects_bad_header_and_reserved_flags() {
        let mut buf = Vec::new();
        Ping { client_ms: 1 }.encode(&mut buf).unwrap();
        let mut bad_magic = buf.clone();
        bad_magic[0] = b'X';
        assert_eq!(Frame::parse(&bad_magic), Err(WireError::BadMagic));
        let mut bad_flags = buf.clone();
        bad_flags[3] = 1;
        assert_eq!(Frame::parse(&bad_flags), Err(WireError::InvalidValue));
        assert_eq!(Frame::parse(&buf[..3]), Err(WireError::Truncated));
    }

    #[test]
    fn wrong_kind_is_rejected() {
        let mut buf = Vec::new();
        Ping { client_ms: 1 }.encode(&mut buf).unwrap();
        let frame = Frame::parse(&buf).unwrap();
        assert_eq!(Pong::decode_frame(frame), Err(WireError::UnexpectedKind));
    }

    #[test]
    fn trailing_payload_bytes_are_rejected() {
        let mut buf = Vec::new();
        Ping { client_ms: 1 }.encode(&mut buf).unwrap();
        buf.push(0);
        assert_eq!(Ping::decode_frame(Frame::parse(&buf).unwrap()), Err(WireError::TrailingBytes));
    }

    #[test]
    fn reliable_roundtrips_and_enforces_limits() {
        let msg = Reliable {
            ack_upto: 12,
            ack_mask: 0b1010,
            items: vec![
                (13, Item::Entity { net: 1, owner: 2, kind: 3, local: 4 }),
                (14, Item::Node { net: 9, node: 7, version: 2, data: vec![1, 2, 3] }),
                (15, Item::Blob { kind: 8, more: true, data: vec![0x55; 40] }),
            ],
        };
        let mut buf = Vec::new();
        msg.encode(&mut buf).unwrap();
        let expected = 4 + 4 + 4 + 1 + msg.items.iter().map(|(_, i)| 4 + i.encoded_len()).sum::<usize>();
        assert_eq!(buf.len(), expected);
        let decoded = Reliable::decode_frame(Frame::parse(&buf).unwrap()).unwrap();
        assert_eq!(decoded, msg);

        let empty = Reliable { ack_upto: 0, ack_mask: 0, items: Vec::new() };
        buf.clear();
        assert_eq!(empty.encode(&mut buf), Err(WireError::InvalidValue));
        assert!(buf.is_empty());
        let too_many = Reliable {
            ack_upto: 0,
            ack_mask: 0,
            items: (0..=MAX_RELIABLE_ITEMS as u32).map(|seq| (seq, Item::Gone { net: 1 })).collect(),
        };
        assert_eq!(too_many.encode(&mut buf), Err(WireError::InvalidValue));
        assert!(buf.is_empty());

        let mut frame = Vec::new();
        begin(Kind::Reliable, &mut frame);
        write_u32(&mut frame, 0);
        write_u32(&mut frame, 0);
        write_u8(&mut frame, 0);
        assert_eq!(Reliable::decode_frame(Frame::parse(&frame).unwrap()), Err(WireError::InvalidValue));
        frame.clear();
        begin(Kind::Reliable, &mut frame);
        write_u32(&mut frame, 0);
        write_u32(&mut frame, 0);
        write_u8(&mut frame, 1);
        write_u32(&mut frame, 1);
        write_u8(&mut frame, 99);
        assert_eq!(Reliable::decode_frame(Frame::parse(&frame).unwrap()), Err(WireError::InvalidValue));

        let oversized = Reliable {
            ack_upto: 0,
            ack_mask: 0,
            items: (0..8)
                .map(|seq| (seq, Item::Blob { kind: 1, more: false, data: vec![0; crate::item::MAX_ITEM_DATA] }))
                .collect(),
        };
        buf.clear();
        assert_eq!(oversized.encode(&mut buf), Err(WireError::PayloadTooLarge));
        assert!(buf.is_empty());
    }

    #[test]
    fn voice_messages_roundtrip_and_enforce_limits() {
        let state = VoiceState { channel: 5, listens: vec![5, 6, -1] };
        let mut buf = Vec::new();
        state.encode(&mut buf).unwrap();
        assert_eq!(buf.len(), 4 + 4 + 1 + 12);
        assert_eq!(VoiceState::decode_frame(Frame::parse(&buf).unwrap()).unwrap(), state);
        let too_many = VoiceState { channel: 1, listens: vec![1; MAX_VOICE_TARGETS + 1] };
        buf.clear();
        assert_eq!(too_many.encode(&mut buf), Err(WireError::InvalidValue));
        assert!(buf.is_empty());

        let voice = Voice {
            seq: 7,
            flags: 3,
            range: 15.5,
            channels: vec![5, 6],
            players: vec![2, 9],
            data: vec![0xFC; 20],
        };
        buf.clear();
        voice.encode(&mut buf).unwrap();
        assert_eq!(Voice::decode_frame(Frame::parse(&buf).unwrap()).unwrap(), voice);
        let mut bad_range = voice.clone();
        bad_range.range = f32::NAN;
        buf.clear();
        assert_eq!(bad_range.encode(&mut buf), Err(WireError::InvalidValue));
        assert!(buf.is_empty());
        let mut bad_data = voice.clone();
        bad_data.data = vec![0; MAX_VOICE_DATA + 1];
        assert_eq!(bad_data.encode(&mut buf), Err(WireError::InvalidValue));
        assert!(buf.is_empty());
        let mut bad_channels = voice.clone();
        bad_channels.channels = vec![1; MAX_VOICE_TARGETS + 1];
        assert_eq!(bad_channels.encode(&mut buf), Err(WireError::InvalidValue));
        let mut bad_players = voice.clone();
        bad_players.players = vec![1; MAX_VOICE_TARGETS + 1];
        assert_eq!(bad_players.encode(&mut buf), Err(WireError::InvalidValue));
        assert!(buf.is_empty());

        let mut frame = Vec::new();
        begin(Kind::Voice, &mut frame);
        write_u16(&mut frame, 1);
        write_u8(&mut frame, 0);
        write_f32(&mut frame, 1.0).unwrap();
        write_u8(&mut frame, (MAX_VOICE_TARGETS + 1) as u8);
        assert_eq!(Voice::decode_frame(Frame::parse(&frame).unwrap()), Err(WireError::InvalidValue));

        let from = VoiceFrom { from: 3, seq: 7, range: 15.5, data: vec![1, 2, 3] };
        buf.clear();
        from.encode(&mut buf).unwrap();
        assert_eq!(VoiceFrom::decode_frame(Frame::parse(&buf).unwrap()).unwrap(), from);
        let ack = VoiceAck { seq: 7, heard_by: 3, flags: 1 };
        buf.clear();
        ack.encode(&mut buf).unwrap();
        assert_eq!(buf.len(), 4 + 5);
        assert_eq!(VoiceAck::decode_frame(Frame::parse(&buf).unwrap()).unwrap(), ack);
        let mut bad_from = from.clone();
        bad_from.data = vec![0; MAX_VOICE_DATA + 1];
        buf.clear();
        assert_eq!(bad_from.encode(&mut buf), Err(WireError::InvalidValue));
        assert!(buf.is_empty());
    }

    #[test]
    fn global_blips_roundtrip_and_validate_parts() {
        let mut blips = GlobalBlips {
            seq: 99,
            part: 1,
            parts: 2,
            players: vec![(3, [1.0, 2.5, -3.0]), (7, [-4.0, 0.5, 6.0])],
        };
        let mut buf = Vec::new();
        blips.encode(&mut buf).unwrap();
        assert_eq!(buf.len(), 4 + 4 + 3 + 2 * (2 + 12));
        assert_eq!(GlobalBlips::decode_frame(Frame::parse(&buf).unwrap()).unwrap(), blips);

        let empty = GlobalBlips { seq: 1, part: 0, parts: 1, players: Vec::new() };
        buf.clear();
        empty.encode(&mut buf).unwrap();
        assert_eq!(GlobalBlips::decode_frame(Frame::parse(&buf).unwrap()).unwrap(), empty);

        let mut bad = blips.clone();
        bad.parts = 0;
        buf.clear();
        assert_eq!(bad.encode(&mut buf), Err(WireError::InvalidValue));
        bad.parts = 1;
        assert_eq!(bad.encode(&mut buf), Err(WireError::InvalidValue));
        bad.part = 0;
        bad.players = vec![(1, [0.0, 0.0, 0.0]); MAX_GLOBAL_BLIPS_PER_PACKET + 1];
        assert_eq!(bad.encode(&mut buf), Err(WireError::InvalidValue));
        assert!(buf.is_empty());
        let mut bad = blips.clone();
        bad.players[0].1[1] = f32::INFINITY;
        assert_eq!(bad.encode(&mut buf), Err(WireError::InvalidValue));
        assert!(buf.is_empty());

        let mut frame = Vec::new();
        begin(Kind::GlobalBlips, &mut frame);
        write_u32(&mut frame, 1);
        write_u8(&mut frame, 0);
        write_u8(&mut frame, 1);
        write_u8(&mut frame, (MAX_GLOBAL_BLIPS_PER_PACKET + 1) as u8);
        assert_eq!(GlobalBlips::decode_frame(Frame::parse(&frame).unwrap()), Err(WireError::InvalidValue));
        frame.clear();
        begin(Kind::GlobalBlips, &mut frame);
        write_u32(&mut frame, 1);
        write_u8(&mut frame, 0);
        write_u8(&mut frame, 1);
        write_u8(&mut frame, 1);
        write_u16(&mut frame, 2);
        write_f32(&mut frame, 1.0).unwrap();
        write_f32(&mut frame, 2.0).unwrap();
        write_f32(&mut frame, 3.0).unwrap();
        buf.clear();
        blips.seq = 1;
        blips.parts = 1;
        blips.part = 0;
        blips.players.truncate(1);
        blips.players[0] = (2, [1.0, 2.0, 3.0]);
        assert_eq!(GlobalBlips::decode_frame(Frame::parse(&frame).unwrap()).unwrap(), blips);
    }

    #[test]
    fn gameplay_feature_bit_is_part_of_known_features() {
        assert_eq!(FEATURE_GAMEPLAY_V3, 4);
        assert_eq!(KNOWN_FEATURES, 7);
        assert_ne!(FEATURE_GAMEPLAY_V3 & KNOWN_FEATURES, 0);
    }
}
