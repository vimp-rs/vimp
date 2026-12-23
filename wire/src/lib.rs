pub mod codec;
pub mod error;
pub mod frame;
pub mod handshake;
pub mod item;
pub mod legacy;
pub mod messages;
pub mod pose;
pub mod snapshot;

pub use error::WireError;
pub use frame::{Frame, Kind, DEFAULT_PORT, HEADER_LEN, MAGIC, MAX_DATAGRAM, PROTOCOL_VERSION};
pub use handshake::{client_handle_reply, client_probe, encode_accept, server_inspect_hello, HelloKind, Reply, ServerHello};
pub use item::{Item, MAX_ITEM_DATA};
pub use legacy::{Extension, WireKind};
pub use messages::{
    Ack, Bye, GlobalBlips, Info, InfoReply, Move, Ping, Pong, Ready, ReadyAck, Refuse, Reliable, Voice, VoiceAck,
    VoiceFrom, VoiceState, FEATURE_GAMEPLAY_V3, FEATURE_QUANTIZED_POSE, FEATURE_SNAPSHOT_V3, KNOWN_FEATURES,
    MAX_GLOBAL_BLIPS_PER_PACKET, MAX_RELIABLE_ITEMS, MAX_VOICE_DATA, MAX_VOICE_TARGETS,
};
pub use pose::{Pose, POSE_BYTES};
pub use snapshot::{
    encode_snapshot, max_entries_per_datagram, SnapshotEntry, SnapshotIter, SnapshotView, SNAPSHOT_ENTRY_BYTES,
};
