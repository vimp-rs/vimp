# Rust rewrite status

Branch: `rust-rewrite`, cut from upstream `develop` at `7f04472` (v0.3.8-beta.2).

This document tracks what actually exists in the rewrite. Anything marked planned is not implemented yet.

## Implemented

### `wire/` (`vimp-wire`)

Clean-break wire protocol 3 plus the legacy v2 bridge. Specification: `docs/PROTOCOL-V3.md`.

- Framed datagrams (`V3` magic, kind, reserved byte, datagram budget), checked little-endian codec, quantized 25-byte pose, fixed-size messages, zero-copy snapshot view/encoder.
- Gameplay v3 channel: reliable item codec (`Entity`, `PlayerBaseline`, `Gone`, `Node`, `Event`, `Claim`, `Blob` with 200-byte data cap and legacy conversion), `Reliable` batch frames with piggybacked acks, `VoiceState`/`Voice`/`VoiceFrom`/`VoiceAck`, `GlobalBlips`, and `FEATURE_GAMEPLAY_V3` (bit 2) gating.
- Legacy helpers on top of `vimp-proto`: full v2 `HELLO` builder, `V3WIRE` capability extension, extension stripping, feature negotiation, wire classification.
- Dual-stack handshake: new client probe, reply classification (`ReadyAck`, legacy `WELCOME`, both `REFUSE` formats), server HELLO inspection and acceptance encoding (`ReadyAck` for v3 probes, legacy `WELCOME` for stock clients and unsupported extension versions).
- 44 unit tests covering codec bounds, snapshot limits, item roundtrips/limits, gameplay message validation, handshake fallback, refusal paths and legacy/wire pose conversion.

### `present/` (`vimp-present`)

Overlay presentation backend and in-game console, split into a platform-neutral scene/console core and a Windows Direct2D/DirectWrite/WIC renderer.

- `scene`: `Scene` item list (rect, quad, triangle, text run, image) built from `vimp-ui::DrawList` ops or from hook overlay items. Hook overlay items convert from normalized coordinates to viewport pixels, packed `0xRRGGBBAA` to `Color`, px floor 6, skip alpha-0/empty/zero-size items, image opacity byte to float, and carry the texture path list.
- `text`: embedded Barlow Condensed TrueType assets (SemiBold 600, Bold 700, ExtraBold 800, BlackItalic 900 italic) mapped from `vimp_ui::Font`; `Plain` maps to Segoe UI Semibold (system collection).
- `line`: `LineEdit` text field ported from `chatedit.h` (UTF-8 cursor and word movement, Shift selection, select-all, Backspace/Delete by character or word, cleaned single-line paste, character cap).
- `logtree`: tree reader ported from `logtree.h` for JSON-like objects/arrays printed inside log lines (quoted keys, nested script prints, work/depth/size limits, plain text and traceback rejection), with `sized`, `cut_to` and `preview`.
- `console`: console core ported from `concore.h`/`console.h`/`consoleview.h`: line normalisation (colour codes stripped, tabs to four spaces, CR dropped, trailing newlines trimmed, 16,384-character cap), optional leading `[HH:MM:SS.mmm] ` timestamp parsed into its own `HH:MM:SS` field, 2,000 lines / 4 MiB text cap, `level_of`/`said_level` classification, `words`/`rest`/`on_off`/`matches`/`shared`/`filter_of`, `wrap` with first/rest widths and UTF-8-safe breaks, cached row layout, JSON tree folding with pick/step/reveal navigation and picked-text extraction (plain quoted strings lose their quotes), filter passes (`All`/`Errors`/`Warnings` plus every word; own lines newer than a filter change always pass), 50-entry history with draft restore, live Ctrl+F finding, Ctrl+E level cycle, Ctrl+Up/Down picking, Enter fold/submit, PgUp/PgDn scroll with legacy to-end and fresh-line scroll preservation, clipboard edit events, Tab completion over builtin and extra names, 1500 ms flash, deferred picked-line copy, and commands `help`, `clear`, `filter`, `cmdlist`, `say`, `quit`.
- Console painting uses the legacy `consoleview.h` geometry (16 px inset, 44% height, 21 px rows, 36 px entry bar, time column, error/warning accent bars, picked highlight, filter word highlights, fold arrows, key hints, scroll label, selection and blink caret).
- Windows `clipboard`: `clipboard_text`/`set_clipboard_text` over `CF_UNICODETEXT`.
- Windows text engine: DWrite in-memory font loader and font-set collection over the embedded TTFs, cached `IDWriteTextFormat`s and text layouts keyed by text/face/px/tracking, tracking via `IDWriteTextLayout1::SetCharacterSpacing`, and collection family lookup that resolves the family name DWrite exposes (the WWS-stripped `Barlow`) instead of assuming the TTF family string. `TextMetrics` shares the same engine with the renderer.
- Windows renderer (`Presenter`): Direct2D `ID2D1DCRenderTarget` drawing into a 32bpp top-down DIB section, solid-brush rectangles, path-geometry quads/triangles, DWrite text with optional offset shadow, WIC-decoded textures converted to 32bpp PBGRA and cached per path, and presentation through `UpdateLayeredWindow` to a click-through, no-activate, tool-window, topmost layered popup (`ViceHookOverlay`). Game window lookup ranks visible unowned `sgaWindowClass` windows of this process first and excludes overlay/console/larp-backdrop classes, matching `client/gamewindow.h`.
- 49 unit tests: scene/overlay conversions, font asset checks, DWrite metrics and tracking, console core parity (classification, wrap, filters, picking/folding, history, clipboard events, commands, rendering), line editing, log tree parsing, game window ranking, and offscreen D2D render assertions (opaque rect pixel, alpha triangle pixels, rendered text pixels, shared metrics engine).

### `hook/` (`vimp-hook`)

Rust replacement for ViceHook, built as both `cdylib` (`vimp_hook.dll`, 23 C exports matching the ViceHook SDK) and `rlib` for tests.

- `pattern`: byte/nibble/wildcard signature scanner with anchor search.
- `pe`: mapped PE64 parser, sections, export table, exception directory.
- `process`: module lookup, readable-region scanner, thread suspension guard.
- `detour`: `iced-x86` prologue relocation, near trampoline allocation, relative/absolute jump patches, enable/disable/restore with instruction cache flush.
- `natives`: native handler discovery from the PE exception directory (same signature technique as ViceHook's `scanNatives`), `Invoker` with `nativeInit`/`nativePush64`/`nativeCall` semantics (32 argument cells, 16 result cells, owner-thread check), and a reusable vectored-exception guard (`guard_call`) that recovers from fatal faults in native handlers, engine calls and guarded memory reads.
- `schedule`: script-thread election matching ViceHook (`kElectFrames = 60` warmup, `kLostFrames = 90` replacement, tie to the smaller thread id, reload re-election).
- `fiber`: script registry and Win32 fibers (1 MiB stacks) with cooperative `scriptWait(ms)` wake scheduling, registration from inside a running fiber without deadlock, unregister by module and dead-fiber cleanup.
- `overlay`: per-frame display list (rect/text/image in normalized coordinates, alpha-0 skip, opacity clamp), texture path registry, max-5 toast queue with 4500 ms lifetime and 400 ms fade.
- `input`: `BlockState` (per-frame `blockGameInput`, 500 ms lapse), `PadPoller` (4 XInput slots, empty-slot 2 s retry, merged pads with OR buttons / max triggers / furthest stick), gamepad VK mapping with trigger threshold, keyboard edge polling and Insert reload trigger; Windows hooks on `GetAsyncKeyState` and `XInputGetState`.
- `plugin`: `*.asi` discovery and shadow-copy to `%TEMP%\ViceHook\<pid>-<gen>`, shadow sweep, guarded load with DLL search dirs, `GetModuleFileNameW/A` detours that report the original hook folder for shadowed plugins, and plugin unload/reload with script and keyboard-handler cleanup.
- `spawn`: object/ped/vehicle create-native cell layouts for build 1.0.2.1, TLS script-program discovery (gs:[0x58] slot scan with vtable/program validation), per-program task type token lookup, strong-handle resolution, pin/unpin engine calls, and up-to-300-frame task completion wait.
- `present`: per-tick scene composition from the published overlay, toast list, texture registry and console; console key routing (F8 toggles and is never passed on, Esc/Enter, edit/history/pick/fold/scroll keys, Ctrl+letter commands with Ctrl/Shift mods, printable characters from `ToUnicodeEx`); clipboard copy/paste plus deferred picked-line copy drained after composition; console commands run through `run_line` with `say` warning when not connected and `quit` logging then terminating the process; log drain maps warn/error levels and classifies Info lines with `level_of`; `PresentHost` lazily creates the `Presenter` in the tick thread and logs creation/render failures once.
- `session`: `.CRT$XCU` startup thread (skipped when loaded as the main executable), game image discovery (module prefix `victory-image-`/`darner-image-`/`larp-image-` or CodeView PDB `game_scarlett_master.pdb`, >= 64 MiB, largest match), native binding, `PLAYER_PED_ID` detour driving the election, keyboard/pad polling, script fibers, plugin reload, overlay publish, frame-count/thread-id guarded calls, logging. Each tick feeds new log lines and captured keys to the console before keyboard handlers run, requests `VH_BLOCK_KEYBOARD | VH_BLOCK_PAD_NAV` through `BlockState` while the console is open (and on its closing frame), and renders the overlay plus open console after publishing the frame.
- `log`: `ViceHook.log` file plus a 1024-line in-memory ring with sequence numbers for console tailing; `logf!`, `logwarn!`, `logerror!` macros and `since(cursor)` drain.
- `input`: keyboard text translation for the console uses `ToUnicodeEx` with modifier state read through the original `GetAsyncKeyState` trampoline and the thread keyboard layout; Ctrl/Shift state polling covers left and right modifier keys.
- `api` / `exports`: ABI types (`Entity`, `Vector3`, `VhPad` with layout asserts) and all SDK exports: `scriptRegister`, `scriptUnregister`, `scriptWait`, `nativeInit`, `nativePush64`, `nativeCall`, `nativeExists`, `keyboardHandlerRegister`, `keyboardHandlerUnregister`, `blockGameInput`, `getPadState`, `drawRect`, `drawText`, `createTexture`, `drawImage`, `showNotification`, `spawnObject`, `spawnPed`, `spawnVehicle`, `getGameVersion`, `getHookVersion`, `logLine`, `getGameBase`.
- 62 unit tests covering the existing scanners/detours, election, fibers (including suspend/resume/unregister and reentrant registration), overlay/toast/alpha math, input block/merge/poller, plugin discovery/shadow/sweep, game image and PDB selection, spawn cell packing, log ring sequencing, overlay/console scene composition, console key capture/routing and command handling.
- Not verified inside GTA VI yet: the cdylib builds and exports the 23-function SDK table, but in-game tick behavior, live layered overlay presentation on the real game window, SDL3 pad reading under larp, and real spawning still need a live game test.

### `net/` (`vimp-net`)

Headless client session core.

- `ClientCore`: probes every second with the extended legacy `HELLO`, selects v3 on `ReadyAck`, falls back to the existing `vimp-proto` legacy client on stock `WELCOME` while keeping the same session number, records refusals (short reason + full legacy text), and routes subsequent datagrams to the selected stack.
- `V3Client`: server clock sync (initial offset from `ReadyAck`, RTT/offset from `Pong`), snapshot tracking with stale-tick rejection, queued moves stamped with the shared clock and increasing sequence numbers, reliable item send/receive with ack, retransmit and ordered delivery (`queue_item`, `send_blob`, `take_v3_items`), voice state/voice send and `VoiceFrom`/`VoiceAck` intake, `GlobalBlips` intake, all gated on `FEATURE_GAMEPLAY_V3`; `Bye`/`Refuse` handling and ack/bye queues.
- 16 unit tests plus 3 integration tests: legacy-stack fallback on a stock `WELCOME`, password-gated refusal, and a full v3 client ↔ v3 server exchange (probe → `ReadyAck` → ping/pong → move → snapshot and gameplay items seen by another client).

### `runtime/` (`vimp-client`)

Headless client runtime above `vimp-net`: connection state, local move pacing, remote interpolation, timeout cleanup and the protocol-neutral session state the game client needs. It has no game-memory or rendering dependencies, so it runs in tests and in the future hook cdylib.

- `PoseTimeline`: shared-clock sample buffer with wrap-safe ordered insertion, duplicate rejection, capped extrapolation, shortest-way heading interpolation, and optional Hermite position/velocity interpolation for close samples.
- `RemoteWorld`: remote entity registry built from V3 snapshot entries, per-entity timelines, playback at `server_now - interpolation_delay_ms`, timeout expiry, and pose output converted to legacy game pose units.
- `chatcmd`: port of `chatcmd.h` with the 23 command specs, command word/rest/argument parsing, clock-time parsing, `vimpChat` info.json parsing (`listed`, `fallback`, lowercased commands), local/server/unknown/fallback routing, reliable fallback request bytes, command matching, UTF-8-safe Tab completion, and `/me` action extraction.
- `roster`: port of `roster.h` with all-or-nothing player list parsing and player list merge (nearest in-range first, unnamed in-range by id, far players by lowercase name then id, deduplicated against in-range entries, self excluded from the far list).
- `serverui`: port of `serverui.h` with the seven built-in UI parts, their convars, labels and resource features; global/per-part convar precedence; `vimp_features` exact-name gating; and `Off` read/list/equality.
- `resmon`: port of the console resmon helpers with `Row` sorting, KiB/MiB and ms formatting, strict `KIND_RESMON` decoding (rejects short, cut-short and trailing-byte bodies), and `ResmonState` for toggle commands, one-second server asks while enabled, sorted server answers and status/answer timestamps.
- `ClientRuntime`: drives `ClientCore` with a local pose at a configurable move rate, emits connect/refuse/close/remote-expiry events, feeds V3 snapshots into `RemoteWorld`, and reads legacy remotes straight from `vimp-proto` timelines when negotiated. On every connect or player-id change it resets per-session roster, convar, server UI and resmon server state and sends `KIND_HELLO_CHAT` and `KIND_HELLO_PLAYERS`. It drains whole legacy blobs and reassembles V3 `Item::Blob` pieces, handling `KIND_CHAT`, `KIND_PLAYERS`, `KIND_CONVAR` (recomputing `serverui::Off` and emitting changes), and `KIND_RESMON`; it also exposes roster, convar, server UI, server chat and resmon state, `send_blob`/`send_chat`, and the periodic resmon ask. V3 blob sends return `SendError::Unsupported` when `FEATURE_GAMEPLAY_V3` was not negotiated.
- 25 unit tests plus 6 integration tests (including real `vimp-server` flows): two v3 runtimes connect, move, interpolate, expire and send `Bye`; legacy fallback plays back remote poses and sends moves; a v3 runtime receives the server welcome chat and roster, sees roster updates on join and relays chat to another player; the legacy stack reassembles split roster/chat/convar/resmon blobs; v3 multi-piece blob assembly and gameplay feature gating are covered.

### `server/` dual-stack bridge

The existing `vimp-server` now accepts both wire protocols on the same UDP endpoint.

- `server_inspect_hello` runs before legacy `HELLO` parsing; a compatible `V3WIRE` extension negotiates features, selects `WireProtocol::V3` for that player, and the accept reply is a V3 `ReadyAck` instead of a legacy `WELCOME`. Stock clients and unsupported extension versions stay on the legacy path.
- V3 connections handle `Ping` → `Pong`, `Move` (fed into the same entity/movement-check/relay path as legacy moves), `Ack`, `Bye`, and `Info` → `InfoReply`. Legacy frames from a V3 player are rejected.
- V3 gameplay (`FEATURE_GAMEPLAY_V3`): `Reliable` frames feed the same `RelRecv`/`RelSend` state, scoped entity/node/event/blob traffic and acks/retransmits used by legacy players, emitted as v3 `Reliable` and `Ack` frames on datagrams, instant relay and ticks; `VoiceState`/`Voice` route through the shared voice logic and deliver `VoiceFrom`/`VoiceAck`; global blips are emitted as `GlobalBlips`; kicks/`put_out` send v3 `Refuse`. V3 peers never negotiate `NET_TOKEN` and v3 frames are not token-wrapped. Without bit 2 a v3 player gets only base frames and gameplay input is ignored.
- On each tick, V3 players receive V3 `Snapshot` frames built from the same scoped pose list plus due reliable frames; legacy instant relay and reliable legacy transmits are skipped for V3 players. Legacy clients keep receiving legacy frames alongside V3 players.
- Deferral (`connecting`) connections keep their negotiated V3 mode through `Connect::Allow`.
- 13 integration tests: 5 in `server/tests/v3_wire.rs` (handshake/ping/info/bye, stock-client legacy behavior, cross-player V3 snapshots and stale-sequence rejection, zero shared features plus unsupported extension fallback, password refusal) and 8 in `server/tests/v3_gameplay.rs` (reliable chat blobs both ways with acks, entity/node scope delivery, retransmit-until-acked, voice routing/state/mute, global blips, kick refusal, zero-feature gameplay gate, mixed legacy + v3 coexistence).

### `ui/` (`vimp-ui`)

Headless Rust replacement for the `ui_kit.h` drawing layer and the `ui.h` view models. No GDI+, no Windows calls, no game state: widgets turn plain view structs into a display list that a future overlay backend executes.

- Palette and theme: `Theme` with the 12 brand colours, named `set_colour` overrides, health/ping/name-colour helpers, packed `Color` with alpha quantization matching the C++ `rgba()`.
- Painter and display list: `Viewport` (`u()` design-unit scaling, 320×200 minimum), `DrawList` with `Rect`, `Quad`, `Triangle` and `Text` ops, `Painter` primitives (`rect`, `slant`, `plate`, 5:2:1 `stripe`, `dot`, `text`, `plain`), text/shadow emission and alignment.
- Text utilities: `Metrics` trait with deterministic `ApproxMetrics` implementation (so layout runs without font files), `wrap`, `plain_wrap`, UTF-8 `fit_to`, `metres`, `short_join_path`, `upper`.
- Widgets mirrored from `ui_kit.h`: name tags with health bar, state/distance sub-plate, talking bars and typing dots; top-right player list with key chip, health/status/distance columns, alternating rows, name truncation and `AND N MORE` footer; join/load screen with progress bar, status box and session log; bottom-left connection badge with all link states and wrapped reason panel; connection-lost countdown box; notice queue; chat box with entry bar (`SAY`/`CMD` chip, selection, cursor, scroll), command hints and line kinds (player, `/me`, system, note); FPS badge; segmented meter bar; microphone/speaker/voice corner widgets.
- `UiState`: settings validation, theme, viewport/timer, roster state, notice queue (max 5, fade, expiry), chat history (200 lines), link state and entry scroll offset.
- 10 unit tests plus 13 layout integration tests covering primitives/geometry, palette, tag, player list, badge states, notices, lost box, join screen, chat classification/wrapping/entry/hints, FPS/meter/voice widgets and state behavior.

## Planned, not started

- F8 console host commands and views: settings (`debug`, `prompt_debug`, `fps`, `tag_range`, `ui_scale`), test commands, chat-resource-server command registry (extra command names are supported for Tab completion, but nothing registers them yet), `resmon` panel and `profiler` views, and wiring `say`/`quit` to a live server connection instead of the not-in-a-server warning.
- SDL3 pad hooks under larp; per-frame sweeper for tasks that outlive the 300-frame spawn wait; live in-game testing of the Direct2D overlay and console on the real game window.
- Game-facing client layer: game memory layer, entity sync against the game world, scripting host, resources, voice, hook integration.
- UI backend wiring: wiring `UiState` views (tags, chat, player list, join screen, notices, badges, menus) to the live client runtime and the overlay presenter, chat input with clipboard/selection, NUI bridge.
- Legacy protocol removal once stock client/server support is no longer needed: drop the `vimp-proto` wire path and remaining legacy-only branches after v3 adoption.
- CLI/launcher rewrite and packaging.
- Performance benchmarks: budgets and before/after numbers are not measured yet.
