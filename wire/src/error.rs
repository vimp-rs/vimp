use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireError {
    Truncated,
    BadMagic,
    UnsupportedVersion(u16),
    InvalidValue,
    UnknownKind(u8),
    UnexpectedKind,
    PayloadTooLarge,
    TrailingBytes,
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WireError::Truncated => f.write_str("truncated packet"),
            WireError::BadMagic => f.write_str("bad packet magic"),
            WireError::UnsupportedVersion(v) => write!(f, "unsupported wire version {v}"),
            WireError::InvalidValue => f.write_str("invalid field value"),
            WireError::UnknownKind(k) => write!(f, "unknown message kind {k}"),
            WireError::UnexpectedKind => f.write_str("unexpected message kind"),
            WireError::PayloadTooLarge => f.write_str("packet exceeds datagram budget"),
            WireError::TrailingBytes => f.write_str("trailing bytes after payload"),
        }
    }
}

impl std::error::Error for WireError {}
