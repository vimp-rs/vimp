pub mod codec;
pub mod error;
pub mod frame;
pub mod handshake;
pub mod legacy;
pub mod messages;
pub mod pose;
pub mod snapshot;

pub use error::WireError;
pub use frame::{Frame, Kind, DEFAULT_PORT, HEADER_LEN, MAGIC, MAX_DATAGRAM, PROTOCOL_VERSION};
pub use handshake::{client_handle_reply, client_probe, encode_accept, server_inspect_hello, HelloKind, Reply, ServerHello};
pub use legacy::{Extension, WireKind};
pub use messages::{
    Ack, Bye, Info, InfoReply, Move, Ping, Pong, Ready, ReadyAck, Refuse, FEATURE_QUANTIZED_POSE,
    FEATURE_SNAPSHOT_V3, KNOWN_FEATURES,
};
pub use pose::{Pose, POSE_BYTES};
pub use snapshot::{
    encode_snapshot, max_entries_per_datagram, SnapshotEntry, SnapshotIter, SnapshotView, SNAPSHOT_ENTRY_BYTES,
};
