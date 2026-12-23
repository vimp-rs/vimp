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

Negotiated features are always `client_features & server_features & KNOWN_FEATURES`. Unknown bits are ignored. Zero shared features is valid: the base frame set still works.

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
- `wire::messages`: fixed-layout messages
- `wire::snapshot`: zero-copy snapshot view and encoder
- `wire::legacy`: legacy v2 helpers, `V3WIRE` extension, wire classification
- `wire::handshake`: client probe/reply handling and server hello inspection/accept encoding
