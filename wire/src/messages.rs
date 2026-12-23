use crate::codec::{write_str_u16, write_str_u8, write_u16, write_u32, write_u64, write_u8, Reader};
use crate::error::WireError;
use crate::frame::{begin, expect_kind, finish, Frame, Kind};
use crate::pose::Pose;

pub const FEATURE_QUANTIZED_POSE: u32 = 1 << 0;
pub const FEATURE_SNAPSHOT_V3: u32 = 1 << 1;
pub const KNOWN_FEATURES: u32 = FEATURE_QUANTIZED_POSE | FEATURE_SNAPSHOT_V3;
pub const MAX_SERVER_NAME: usize = 128;
pub const MAX_REFUSE: usize = 512;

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
}
