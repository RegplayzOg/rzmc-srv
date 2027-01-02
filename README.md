<div align="center">

# rzmc-srv

**A fast Minecraft Java server written in Rust, aiming to be a full vanilla copy.**

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)
![Minecraft](https://img.shields.io/badge/Minecraft-26.4.1-62b47a)
![Rust](https://img.shields.io/badge/Rust-stable-dea584)

</div>

rzmc-srv is a fork of [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin), the Rust Minecraft server. It follows upstream closely and adds the parts a real community server needs: older clients can join, Bukkit/Paper plugins can run, and server owners can manage it remotely.

> [!WARNING]
> rzmc-srv is experimental. Back up your worlds, and test your plugins before you move a live server to it.

## What you get

| | |
|---|---|
| **Core server** | Minecraft Java **26.4.1** (protocol 779), Pumpkin's multi-threaded Rust core, kept in sync with upstream |
| **Older clients** | The **rzmc-via** add-on translates 26.3, 26.2, 26.1.2 and 1.21.11 clients to 26.4.1, like ViaVersion does on Paper |
| **Plugins** | Experimental **Bukkit/Paper plugin** support through an embedded JVM (Paper API 26.4.1), alongside Pumpkin's own WASM and native plugins |
| **Remote control** | **RCON** server for panels and admin tools |
| **Vanilla parity** | Upstream's work plus our own fixes: commands such as `execute store` and `execute positioned over`, datapack trades, structure features, book enchanting, boats and more |
| **Bedrock** | Bedrock Edition support from upstream (work in progress) |

## The core and the via add-on

The core server only speaks the newest version, 26.4.1. Every other version goes through **rzmc-via**, a separate Rust crate that plugs into the core through a translator hook. The core has no translation code in it.

- Turn translation off without rebuilding: set `enabled = false` under `[addons.via]` in `rzmc.toml`.
- Build without the add-on at all: build the `pumpkin` crate with its `via` feature disabled.

## Add-ons

The `addons/` folder holds big server-side features that hook into the core through small interfaces: **rzmc-via** (older clients) and **rzmc-bukkit** (Bukkit/Paper plugins). Each has a cargo feature on the `pumpkin` crate (`via`, `bukkit`, both on by default) and an `[addons.<name>]` switch in `rzmc.toml`:

```toml
[addons.via]
enabled = true

[addons.bukkit]
enabled = true
```

Plugins are not add-ons. Pumpkin plugins and Bukkit/Paper jars go in the server's `plugins/` folder.

## Building

You need a recent stable Rust toolchain.

```sh
git clone https://github.com/RegplayzOg/rzmc-srv
cd rzmc-srv
cargo build --release
```

The server binary is `target/release/pumpkin`. Run it in an empty folder; on first start it writes `rzmc.toml` and creates the world.

**Translator data.** rzmc-via builds its tables from Mojang's generated data reports, one folder per version, found through the `RZMC_DATA_DIR` environment variable (folders `1.21.11`, `26.1.2`, `26.2`, `26.3`, `26.4.1`). Without that data the build still succeeds, but translation is switched off and only 26.4.1 clients can join.

**Machines with little memory.** A full release build with LTO can run out of memory on 16 GB. This works:

```sh
CARGO_BUILD_JOBS=1 CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo build --release
```

## Bukkit and Paper plugins

Put plugin jars in the `plugins` folder. To turn this off, set `enabled = false` under `[addons.bukkit]`, or build the `pumpkin` crate without its `bukkit` feature. The bridge needs a JDK (25 or newer) on the machine. On first start it downloads the Paper API and its libraries from the Paper and Maven repositories, then compiles the bridge.

Plugin support is partial. Plugins that only use the Bukkit/Paper API have the best chance. Plugins that reach into server internals (NMS) or hook the network layer, such as ProtocolLib, PacketEvents and ViaVersion, do not work yet. Calls the bridge cannot handle are listed in `rzmc-missing.txt`.

## Docker

The `Dockerfile` and `docker-compose.yml` come from upstream and build the server in a container.

## Staying up to date

rzmc-srv merges upstream Pumpkin regularly instead of keeping a patch set, so upstream fixes arrive quickly. Our own code lives in separate crates where possible: `addons/rzmc-via`, `addons/rzmc-bukkit` and the `crates/rzmc-*` crates.

## Credits and license

rzmc-srv is built on [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin) by the Pumpkin contributors. Most of the server is their work; please support the upstream project too.

- Server: [GNU General Public License v3.0](LICENSE), like upstream.
- Plugin API crates (`pumpkin-plugin-api`, `pumpkin-plugin-wit`): MIT or Apache-2.0, as upstream.
- Third-party assets and data: see [assets/NOTICE.md](assets/NOTICE.md).

Minecraft is a trademark of Mojang AB. rzmc-srv is not affiliated with or endorsed by Mojang or Microsoft.
