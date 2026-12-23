use crate::error::WireError;

pub const MAGIC: [u8; 2] = *b"V3";
pub const PROTOCOL_VERSION: u16 = 3;
pub const DEFAULT_PORT: u16 = 7788;
pub const MAX_DATAGRAM: usize = 1200;
pub const HEADER_LEN: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Kind {
    Ready = 1,
    ReadyAck = 2,
    Ping = 3,
    Pong = 4,
    Bye = 5,
    Move = 6,
    Snapshot = 7,
    Ack = 8,
    Info = 9,
    InfoReply = 10,
    Refuse = 11,
    Reliable = 12,
    VoiceState = 13,
    Voice = 14,
    VoiceFrom = 15,
    VoiceAck = 16,
    GlobalBlips = 17,
}

impl Kind {
    pub fn from_u8(value: u8) -> Result<Self, WireError> {
        match value {
            1 => Ok(Kind::Ready),
            2 => Ok(Kind::ReadyAck),
            3 => Ok(Kind::Ping),
            4 => Ok(Kind::Pong),
            5 => Ok(Kind::Bye),
            6 => Ok(Kind::Move),
            7 => Ok(Kind::Snapshot),
            8 => Ok(Kind::Ack),
            9 => Ok(Kind::Info),
            10 => Ok(Kind::InfoReply),
            11 => Ok(Kind::Refuse),
            12 => Ok(Kind::Reliable),
            13 => Ok(Kind::VoiceState),
            14 => Ok(Kind::Voice),
            15 => Ok(Kind::VoiceFrom),
            16 => Ok(Kind::VoiceAck),
            17 => Ok(Kind::GlobalBlips),
            other => Err(WireError::UnknownKind(other)),
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame<'a> {
    pub kind: Kind,
    pub payload: &'a [u8],
}

impl<'a> Frame<'a> {
    pub fn parse(datagram: &'a [u8]) -> Result<Self, WireError> {
        if datagram.len() > MAX_DATAGRAM {
            return Err(WireError::PayloadTooLarge);
        }
        if datagram.len() < HEADER_LEN {
            return Err(WireError::Truncated);
        }
        if datagram[..2] != MAGIC {
            return Err(WireError::BadMagic);
        }
        if datagram[3] != 0 {
            return Err(WireError::InvalidValue);
        }
        let kind = Kind::from_u8(datagram[2])?;
        Ok(Frame { kind, payload: &datagram[HEADER_LEN..] })
    }
}

pub(crate) fn begin(kind: Kind, out: &mut Vec<u8>) {
    out.extend_from_slice(&[MAGIC[0], MAGIC[1], kind.as_u8(), 0]);
}

pub(crate) fn finish(out: &mut Vec<u8>, start: usize, result: Result<(), WireError>) -> Result<(), WireError> {
    if let Err(err) = result {
        out.truncate(start);
        return Err(err);
    }
    if out.len() - start > MAX_DATAGRAM {
        out.truncate(start);
        return Err(WireError::PayloadTooLarge);
    }
    Ok(())
}

pub fn expect_kind(frame: Frame<'_>, expected: Kind) -> Result<&[u8], WireError> {
    if frame.kind != expected {
        return Err(WireError::UnexpectedKind);
    }
    Ok(frame.payload)
}
