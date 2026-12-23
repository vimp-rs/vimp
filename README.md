<p align="center">
  <img src="design/rust/banner.png" alt="vimp-rs · Rust rewrite of VI:MP" width="100%">
</p>

<h1 align="center">vimp-rs</h1>

vimp-rs is a fork of [VI:MP](https://github.com/VI-MP/VI-MP), a multiplayer mod for GTA VI. The goal is to move the client, hooks, launcher and in-game UI to Rust while keeping the existing Rust server, protocol, CLI and bot as the starting point.

> [!IMPORTANT]
> **Fork in active development.** `main` is still upstream VI:MP v0.3.7. The Rust rewrite has not shipped yet; use [upstream VI:MP](https://github.com/VI-MP/VI-MP) to play today.

## In upstream today

VI:MP runs on PC under VODKA/larp with **GTA VI Xbox Series build 1.0.2.1**. Servers use port **7788** over both UDP and TCP.

Upstream syncs players, vehicles and NPCs. It supports text chat, voice and resources written in Lua, JavaScript or C#. The launcher includes a server browser and self-updater.

## Planned for this fork

### Roadmap

1. Record performance baselines and capture stock v0.3.x behavior in compatibility tests.
2. Port the hook engine and client in stages. Check each port against upstream on build 1.0.2.1.
3. Test protocol v2 in both directions against stock peers and between two v2 peers.
4. Replace the launcher and in-game UI. Profile the full stack against the budgets below.

### What changes

| Area | Planned work |
| --- | --- |
| Client | Port roughly 77,000 lines of C++ in `vimp.asi` to Rust. Port `vimp_stream` too. |
| Hooks | Replace ViceHook with a Rust engine for PE and module parsing, pattern scanning, x64 instruction-aware detours and native invocation. Keep addresses in per-build tables and define a plugin ABI. |
| Network | Add a new v2 wire format and isolate v0.3.x handling in a legacy bridge. |
| UI | Build the launcher and in-game UI in Rust. Keep WebView2 only for HTML pages supplied by resources. |
| Scripts | Run CfxLua through `mlua-sys`. Keep optional V8 and .NET hosts behind narrow Rust FFI boundaries. Preserve the Lua sandbox and the client’s `scripts=0` kill switch. |

![Planned Rust components, script hosts and connections to stock VI:MP peers](design/rust/architecture.svg)

### Compatibility

The client and server will negotiate v2 during `HELLO`. Two v2 peers will use the new format directly. The bridge will handle stock traffic on whichever end runs the rewrite.

| Client | Server | Planned test path |
| --- | --- | --- |
| v2 | v2 | Native v2 |
| v2 | Stock v0.3.x | Client bridge |
| Stock v0.3.x | v2 | Server bridge |

Keeping the bridge in separate modules will let us remove it when support for stock peers ends.

### Performance budgets

Measure client frame-time overhead, p99 server tick duration, CPU use, bandwidth, memory, binary size and startup time on upstream first. Use those results to set budgets and compare each port against the same workload.

Candidates for profiling include zero-copy packet decoding, allocation-free sync paths, bounded lock-free queues, structure-of-arrays entity storage, spatial interest culling, batched UDP I/O and batched delta snapshots.

## Repository layout

These paths describe the current upstream tree.

| Path | Contents |
| --- | --- |
| `client/` | C++ game client slated for the Rust port |
| `server/` | Rust dedicated server |
| `proto/` | Shared Rust protocol code |
| `cli/` | Rust command-line tools and launcher backend |
| `launcher/` | HTML and JavaScript launcher UI slated for replacement |
| `bot/` | Rust bot |
| `dotnet/` | C# scripting API |
| `server-data/` | Lua resources submodule |
| `docs/` | [Documentation index](docs/README.md) |
| `tools/` | Development utilities |
| `design/` | Design assets, including [fork graphics](design/rust/) |

## Building / testing

Follow the [upstream build guide in this checkout](docs/BUILDING.md) for v0.3.7. Initialize the `server-data/` submodule before running server tests. There is no Rust client to build yet.

## License and credits

Copyright (C) 2026 VI:MP contributors.

This fork builds on [VI:MP](https://github.com/VI-MP/VI-MP) and the work of its contributors. It is licensed under [GPL-3.0-or-later](LICENSE). See [THIRD_PARTY.md](THIRD_PARTY.md) for third-party notices.

This is a fan project with no affiliation with Rockstar Games or Take-Two Interactive. It includes no game files.
