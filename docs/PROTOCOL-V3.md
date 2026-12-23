# Wire protocol 3 (`vimp-wire`)

This is the clean-break wire protocol for the Rust rewrite, implemented in the `wire` crate (`vimp-wire`). The legacy protocol is already called "version 2" on the wire (`VM` magic, `HELLO.version = 2`), so the new protocol has its own magic and its own version number:

- Datagram magic: `V3` (the legacy protocol uses `VM`)
- Protocol version: `3`
- Default UDP port: `7788`
- Maximum datagram: `1200` bytes
- All integers are little-endian, all floats are IEEE-754 `f32`, and non-finite floats are rejected on encode and decode.

## Frame

Every datagram is a single frame:

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 2 | magic `V3` |
| 2 | 1 | message kind |
| 3 | 1 | reserved flags, must be 0 |
| 4 | n | payload |

Kinds:

| Kind | Name | Direction |
| --- | --- | --- |
| 1 | `Ready` | client to server |
| 2 | `ReadyAck` | server to client |
| 3 | `Ping` | client to server |
| 4 | `Pong` | server to client |
| 5 | `Bye` | both |
| 6 | `Move` | both |
| 7 | `Snapshot` | server to client |
| 8 | `Ack` | both |
| 9 | `Info` | client to server |
| 10 | `InfoReply` | server to client |
| 11 | `Refuse` | server to client |
| 12 | `Reliable` | both |
| 13 | `VoiceState` | client to server |
| 14 | `Voice` | client to server |
| 15 | `VoiceFrom` | server to client |
| 16 | `VoiceAck` | server to client |
| 17 | `GlobalBlips` | server to client |

Kinds 12..17 are the gameplay channel and require the negotiated `FEATURE_GAMEPLAY_V3` bit; a peer that did not negotiate it rejects those frames and the server does not send them to that player.

A payload with trailing bytes, an unknown kind, a wrong kind for the decoded message, or a size over the datagram budget is rejected.

## Messages

Strings are length-prefixed UTF-8: `str_u8` is a `u8` byte length followed by the bytes, `str_u16` is a `u16` byte length. Limits are enforced at decode time.

| Kind | Layout |
| --- | --- |
| `Ready` | `u16 version` (3), `u64 session`, `u32 features` |
| `ReadyAck` | `u16 version` (3), `u16 player_id`, `u16 tick_hz` (non-zero), `u64 server_ms`, `u64 session`, `u32 features` |
| `Ping` | `u64 client_ms` |
| `Pong` | `u64 client_ms`, `u64 server_ms` |
| `Bye` | empty |
| `Move` | `u16 net`, `u32 seq`, `u32 time`, `Pose` |
| `Ack` | `u32 upto`, `u32 mask` |
| `Info` | `u64 client_ms` |
| `InfoReply` | `u64 client_ms`, `u8 players`, `u8 max_players`, `u16 version`, `str_u8 name` (max 128 bytes) |
| `Refuse` | `str_u16 reason` (max 512 bytes) |
| `Reliable` | `u32 ack_upto`, `u32 ack_mask`, `u8 count` (1..255), `count` x (`u32 seq`, `Item`) |
| `VoiceState` | `i32 channel`, `u8 count` (0..64), `count` x `i32 listen_channel` |
| `Voice` | `u16 seq`, `u8 flags`, `f32 range` (finite), `u8 n_channels` (0..64), `n_channels` x `i32`, `u8 n_players` (0..64), `n_players` x `u16`, `u8 len` (0..200), `len` bytes |
| `VoiceFrom` | `u16 from`, `u16 seq`, `f32 range` (finite), `u8 len` (0..200), `len` bytes |
| `VoiceAck` | `u16 seq`, `u16 heard_by`, `u8 flags` |
| `GlobalBlips` | `u32 seq`, `u8 part`, `u8 parts` (`parts != 0`, `part < parts`), `u8 count` (0..32), `count` x (`u16 net`, 3 x `f32` position, finite) |

### Reliable items and `Item`

Reliable delivery uses the same sequencing, windowing, retransmission and acknowledgement rules as the legacy `RelSend`/`RelRecv` layer, carried in `Reliable` frames. Sequence numbers start at 1 in each direction. `ack_upto` is the highest in-order sequence received and `ack_mask` reports the next 32 sequence numbers after `ack_upto + 1`: bit `i` acknowledges sequence `ack_upto + 2 + i`. An `Ack` frame clears or piggybacks the same pair. A `Reliable` frame must carry at least one item; trailing items are reassembled in sequence order, and duplicates are ignored.

Each item starts with a `u8` tag:

| Tag | Item | Layout | Encoded size |
| --- | --- | --- | --- |
| 1 | `Entity` | `u16 net`, `u16 owner`, `u8 kind`, `u16 local` | 8 |
| 2 | `PlayerBaseline` | `u16 net`, `u32 time`, `Pose` | 32 |
| 3 | `Gone` | `u16 net` | 3 |
| 4 | `Node` | `u16 net`, `u8 node`, `u16 version`, `u8 len`, `len` bytes | 7 + len |
| 5 | `Event` | `u16 net`, `u32 time`, `u8 event`, `u8 len`, `len` bytes | 9 + len |
| 6 | `Claim` | `u16 local`, `u8 kind` | 4 |
| 7 | `Blob` | `u8 kind`, `u8 more` (0 or 1), `u8 len`, `len` bytes | 4 + len |

`len` is at most 200 bytes and an item with a larger length, an invalid tag, a non-finite pose, or a `more` byte other than 0 or 1 is rejected. `Blob` pieces of one body carry the same `kind` and `more = 1` on every piece but the last. Legacy `PlayerBaseline` and v3 `PlayerBaseline` convert both ways; the heading is converted from degrees to radians on the way in and back on the way out, and the legacy spin tail is not part of the v3 `Pose`.

### Voice and global blips

`VoiceState` sets the speaker's current channel and the set of channels they listen to; channel 0 is ignored by the server. `Voice` sends a voice payload addressed to explicit channels and/or player ids, optionally limited by `range` when the proximity flag is set; the server clamps range to its configured maximum, applies per-second rate limits and mute handling, and routes the payload as `VoiceFrom` to recipients. `VoiceAck` reports the last sequence the server accepted and how many recipients it went to, with `flags` carrying the same bits as the legacy acknowledgement (including the muted flag).

`GlobalBlips` is the server's periodic player position broadcast. A snapshot larger than 32 players is split into `parts` frames with `part` indexing them; positions are ordinary world coordinates.

`NET_TOKEN` is not negotiated for v3 gameplay peers and v3 frames are never token-wrapped.

### Pose

`Pose` is 25 bytes:

| Field | Wire | Encoding |
| --- | --- | --- |
| position `x y z` | 3 x `f32` | raw IEEE-754, finite |
| heading | `u16` | radians wrapped to `[0, tau)`, quantized to 1/65536 of a turn |
| velocity `x y z` | 3 x `i16` | metres per second times 64, rounded and saturated |
| flags | `u8` | raw |
| rotation `x z` | 2 x `i16` | radians times 8192, rounded and saturated |

### Snapshot

Payload:

| Field | Wire |
| --- | --- |
| tick | `u32` |
| base_seq | `u32` |
| count | `u8` |
| entries | `count` x (`u16 net`, `u32 time`, `Pose`) |

Each entry is `31` bytes (`2 + 4 + 25`). The datagram budget allows at most `38` entries per frame. `SnapshotView` validates the whole payload once and then decodes entries on demand without allocating.

### Feature bits

| Bit | Constant | Meaning |
| --- | --- | --- |
| 0 | `FEATURE_QUANTIZED_POSE` | peer accepts the quantized `Pose` encoding |
| 1 | `FEATURE_SNAPSHOT_V3` | peer accepts v3 `Snapshot` frames |
| 2 | `FEATURE_GAMEPLAY_V3` | peer accepts reliable items, voice frames and global blip frames |

Negotiated features are always `client_features & server_features & KNOWN_FEATURES`. Unknown bits are ignored. Zero shared features is valid: the base frame set still works. Without bit 2 a v3 player still receives `Snapshot` frames but no gameplay frames, and `Reliable`/`VoiceState`/`Voice` frames from it are ignored.

## Dual-stack handshake

The new protocol must coexist with stock VI:MP v0.3.x servers and clients until the legacy layer is removed.

1. The v3 client builds a complete legacy `HELLO` (`VM` magic, version 2, name, key, password, session, client version, server key, Discord pass) and appends a 12-byte extension:
   - bytes 0..6: `V3WIRE`
   - bytes 6..8: `u16` protocol version (3)
   - bytes 8..12: `u32` feature bits
2. A stock legacy server parses the legacy prefix, ignores the trailing extension, and answers with `VM` `WELCOME` (or `REFUSE`). The v3 client classifies the reply by magic and continues in legacy mode using the legacy protocol, keeping the same session number.
3. A new server inspects `HELLO` with `server_inspect_hello`:
   - extension present, version 3: negotiated features are masked, the extension is stripped for legacy parsing, and acceptance is a `V3` `ReadyAck` frame instead of `VM` `WELCOME`;
   - no extension, or a version other than 3: the server stays in legacy mode and replies with `VM` `WELCOME`, so stock clients and future probe versions still connect over legacy.
4. The new client validates a `ReadyAck` by frame magic, kind, version, and echoed `session`. A legacy `WELCOME` that echoes a different session is ignored as stale; an older `WELCOME` without a session is accepted.

Refusals are understood in both formats: v3 `Refuse` frames and legacy `VM` `REFUSE` (including the extended full-text suffix read with `Msg::refuse_text`).

## Module map

- `wire::frame`: magic, header, kind, datagram limits
- `wire::codec`: checked little-endian reader/writer
- `wire::pose`: quantized pose
- `wire::item`: v3 reliable item codec and legacy conversion
- `wire::messages`: fixed-layout messages, reliable/voice/global-blip frames
- `wire::snapshot`: zero-copy snapshot view and encoder
- `wire::legacy`: legacy v2 helpers, `V3WIRE` extension, wire classification
- `wire::handshake`: client probe/reply handling and server hello inspection/accept encoding
