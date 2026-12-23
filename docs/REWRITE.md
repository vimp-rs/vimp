# Rust rewrite status

Branch: `rust-rewrite`, cut from upstream `develop` at `7f04472` (v0.3.8-beta.2).

This document tracks what actually exists in the rewrite. Anything marked planned is not implemented yet.

## Implemented

### `wire/` (`vimp-wire`)

Clean-break wire protocol 3 plus the legacy v2 bridge. Specification: `docs/PROTOCOL-V3.md`.

- Framed datagrams (`V3` magic, kind, reserved byte, datagram budget), checked little-endian codec, quantized 25-byte pose, fixed-size messages, zero-copy snapshot view/encoder.
- Legacy helpers on top of `vimp-proto`: full v2 `HELLO` builder, `V3WIRE` capability extension, extension stripping, feature negotiation, wire classification.
- Dual-stack handshake: new client probe, reply classification (`ReadyAck`, legacy `WELCOME`, both `REFUSE` formats), server HELLO inspection and acceptance encoding (`ReadyAck` for v3 probes, legacy `WELCOME` for stock clients and unsupported extension versions).
- 36 unit tests covering codec bounds, snapshot limits, handshake fallback, refusal paths and legacy/wire pose conversion.

### `hook/` (`vimp-hook`)

Rust replacement foundation for ViceHook.

- `pattern`: byte/nibble/wildcard signature scanner with anchor search.
- `pe`: mapped PE64 parser, sections, export table, exception directory.
- `process`: module lookup, readable-region scanner, thread suspension guard.
- `detour`: `iced-x86` prologue relocation, near trampoline allocation, relative/absolute jump patches, enable/disable/restore with instruction cache flush.
- `natives`: native handler discovery from the PE exception directory (same signature technique as ViceHook's `scanNatives`), `Invoker` with `nativeInit`/`nativePush64`/`nativeCall` semantics (32 argument cells, 16 result cells, owner-thread check), and a vectored-exception guard that recovers from fatal faults inside native handlers and records the exception code.
- 25 tests including a live inline detour roundtrip, module scanning, synthetic PE native discovery and access-violation recovery (debug and release).

### `net/` (`vimp-net`)

Headless client session core.

- `ClientCore`: probes every second with the extended legacy `HELLO`, selects v3 on `ReadyAck`, falls back to the existing `vimp-proto` legacy client on stock `WELCOME` while keeping the same session number, records refusals (short reason + full legacy text), and routes subsequent datagrams to the selected stack.
- `V3Client`: server clock sync (initial offset from `ReadyAck`, RTT/offset from `Pong`), snapshot tracking with stale-tick rejection, queued moves stamped with the shared clock and increasing sequence numbers, acks, `Bye`/`Refuse` handling.
- 12 unit tests plus 3 integration tests: legacy-stack fallback on a stock `WELCOME`, password-gated refusal, and a full v3 client ↔ v3 server exchange (probe → `ReadyAck` → ping/pong → move → snapshot seen by another client).

### `runtime/` (`vimp-client`)

Headless client runtime above `vimp-net`: connection state, local move pacing, remote interpolation and timeout cleanup. It has no game-memory or rendering dependencies, so it runs in tests and in the future hook cdylib.

- `PoseTimeline`: shared-clock sample buffer with wrap-safe ordered insertion, duplicate rejection, capped extrapolation, shortest-way heading interpolation, and optional Hermite position/velocity interpolation for close samples.
- `RemoteWorld`: remote entity registry built from V3 snapshot entries, per-entity timelines, playback at `server_now - interpolation_delay_ms`, timeout expiry, and pose output converted to legacy game pose units.
- `ClientRuntime`: drives `ClientCore` with a local pose at a configurable move rate, emits connect/refuse/close/remote-expiry events, feeds V3 snapshots into `RemoteWorld`, and reads legacy remotes straight from `vimp-proto` timelines when negotiated. Works identically on both protocol stacks.
- 8 unit tests plus 2 integration tests against the real `vimp-server`: two v3 runtimes connect, move, interpolate, expire and send `Bye`; a legacy runtime falls back on stock `WELCOME`, plays back remote poses and sends moves.

### `server/` dual-stack bridge

The existing `vimp-server` now accepts both wire protocols on the same UDP endpoint.

- `server_inspect_hello` runs before legacy `HELLO` parsing; a compatible `V3WIRE` extension negotiates features, selects `WireProtocol::V3` for that player, and the accept reply is a V3 `ReadyAck` instead of a legacy `WELCOME`. Stock clients and unsupported extension versions stay on the legacy path.
- V3 connections handle `Ping` → `Pong`, `Move` (fed into the same entity/movement-check/relay path as legacy moves), `Ack`, `Bye`, and `Info` → `InfoReply`. Legacy frames from a V3 player are rejected.
- On each tick, V3 players receive V3 `Snapshot` frames built from the same scoped pose list; instant legacy relay and reliable legacy transmits are skipped for V3 players, and their legacy reliable outbox is dropped because v3 gameplay channels for events/blobs/entities are not implemented yet.
- Deferral (`connecting`) connections keep their negotiated V3 mode through `Connect::Allow`.
- 5 integration tests in `server/tests/v3_wire.rs` cover handshake/ping/info/bye, stock-client legacy behavior, cross-player V3 snapshots and stale-sequence rejection, zero shared features plus unsupported extension fallback, and password refusal.

## Planned, not started

- `vimp-hook` cdylib: game entry point, tick hook, script fibers, plugin loading, ViceHook SDK exports for legacy plugins.
- Game-facing client layer: game memory layer, entity sync against the game world, scripting host, resources, voice, hook integration.
- UI crate and renderer: frame display list, widgets, text atlas, overlay backend, NUI bridge.
- Server v3 gameplay: move remaining gameplay channels (blobs, events, entities, nodes, chat, voice, resources, scripts) onto v3, then fade out the legacy path.
- CLI/launcher rewrite and packaging.
- Performance benchmarks: budgets and before/after numbers are not measured yet.
