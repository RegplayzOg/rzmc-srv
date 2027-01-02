# rzmc-bukkit: running internals-dependent plugins

Goal: the Bukkit add-on (`addons/rzmc-bukkit` + `crates/rzmc-plugin-host` + `java/bridge`) runs essentially all popular Paper plugins on the 26.4.1 core, including ProtocolLib, PacketEvents/Grim, TAB, DecentHolograms, SkinsRestorer, WorldEdit/WorldGuard, Multiverse, DiscordSRV and simple-voice-chat. Target list: the Evori SMP plugin set.

## Architecture

- **Real Mojang classes for data only.** Load the unobfuscated vanilla 26.4.1 server jar (downloaded at first run from Mojang piston-meta with sha1 check, only after `eula.txt` says true, never redistributed) into the plugin JVM, patched locally with the JDK ClassFile API. Used for packet classes, StreamCodecs, registries, components, NBT, block states. It never simulates a world.
- **Hollow NMS objects.** `MinecraftServer`, `ServerLevel`, `ServerPlayer`, `Connection`, listener objects allocated without constructors (`Unsafe.allocateInstance`), only needed fields filled; live state (position, rotation, level, flags) read from a per-tick Rust snapshot through patched getters.
- **Per-player fake Netty Channel and pipeline with vanilla handler names** (`splitter`, `decoder`, `prepender`, `encoder`, `unbundler`/`bundler`, `packet_handler`), plus a fake server channel whose future sits in the hollow `ServerConnectionListener.channels`, so ProtocolLib/PacketEvents/TAB/DecentHolograms inject exactly as on Paper.
- **Bypass by default.** A connection only goes through Java once a non-builtin handler is in its pipeline. No packet plugins = zero cost. Turning interception off drains first so packets never reorder.
- **Plugins see 26.4.1 packets**, like Paper behind ViaVersion: interception sits before the rzmc-via translator, never inside it.
- **Adapters** for plugins needing real simulation: WorldEdit shim (exists), FAWE shim with bulk section natives, Citizens shim with a Rust NPC player entity.
- The current hand-written NMS stubs (`java/bridge/src/net/minecraft/**`, `NmsBridge.java` player-info mirror thread, `addons/rzmc-bukkit/src/ops/nms.rs`) are replaced, kept only for lite mode until removed.

### Threading

- Tokio threads never call into Java for packets. They push records into a Rust queue (`netq`) and await a oneshot (outbound) or mpsc (inbound).
- Java net threads (`rzmc-net-N`, Netty `SingleThreadEventLoop` subclasses, default 1) block in `Natives.netPoll`, run the pipelines, and return results with `Natives.netPush`.
- Natives called on `rzmc-net` threads must never wait on the tick or on that connection's writer (thread-local flag selects non-waiting variants).
- Mirror state for hollow entities comes from a per-tick `ArcSwap` snapshot.

### Packet path

- Outbound: interceptor chained in `crates/pumpkin-core/src/net/java/mod.rs::outgoing_transform` / `enqueue_entity_packets`, before `PacketSentEvent`; keeps the existing `Transform`/`Transformed` contract (`outgoing.rs`). Each forwarded packet has a seq; writes during the synchronous dispatch become `OUT_RESULT(seq, 0..n)`, later writes `OUT_INJECT` (wire queue, not observed again).
- Inbound: forwarded from `read_player_packet` (async reader task), NOT from the tick-side `Player::filter_inbound_packet`. Results `IN_RESULT` go to the tick queue; `receiveClientPacket` becomes `IN_INJECT`.
- Login/config: same queue with `STATE` markers, from `pending.rs::translate_outgoing/translate_incoming`.
- Lazy decode: messages stay raw `ByteBuf` until an object-level handler needs that packet type (ProtocolLib filter types, bytecode scan of handler classes, else all). Decode failure = pass original bytes, log once per type. Bundles via vanilla packer/unbundler.
- Compression/encryption stay in Rust; no such handlers in the fake pipeline.

### Record format (direct ByteBuffer, little endian)

`[u8 kind][u64 conn][u32 seq][u8 state][u32 len][bytes]`
Rust -> Java: `OPEN, STATE, PLAYER, OUT, IN, CLOSE`. Java -> Rust: `OUT_RESULT (n x len+bytes), IN_RESULT, OUT_INJECT, IN_INJECT, CLOSE_REQ (reason json), NET_WANTS, DRAINED`.

### Core seam (generic, no Bukkit names)

`crates/pumpkin-core/src/net/java/intercept.rs`:

```rust
pub trait JavaPacketInterceptor: Send + Sync {
    fn wants(&self, conn: u64) -> bool;
    fn opened(&self, conn: u64, addr: SocketAddr, protocol: i32);
    fn state(&self, conn: u64, s: ConnectionState);
    fn player(&self, conn: u64, uuid: Uuid, entity_id: i32, name: &str);
    fn closed(&self, conn: u64);
    fn outbound(&self, conn: u64, framed: Bytes) -> Pin<Box<dyn Future<Output = Transformed> + Send>>;
    fn inbound(&self, conn: u64, pkt: RawPacket) -> Pin<Box<dyn Future<Output = Vec<RawPacket>> + Send>>;
}
```

One slot in `PluginManager` next to `java_translators`; `JavaClient::inject_raw_outbound` / `inject_raw_inbound`.

## Plugin requirements

| Plugin | Needs | Phase |
|---|---|---|
| LuckPerms, Vault, PlaceholderAPI | regression after library upgrade | P1 |
| EssentialsX | hollow `MinecraftServer.isRunning`, `CraftServer.syncCommands`, `ItemStack.serializeAsBytes` | P3 |
| PacketEvents / Grim | byte-mode pipeline, server channel injection, hollow chain, `CraftItemStack`; Grim accuracy depends on Pumpkin physics | P1 (+P6) |
| ProtocolLib | real classes + registries + codecs, object pipeline, Craft converters, `getEntityFromID` | P2 |
| TAB | object pipeline, `PaperAdventure`; replaces NmsBridge stubs | P2 |
| DecentHolograms | object pipeline both ways, entity id allocator patch | P2 |
| SkinsRestorer | Rust `player.refresh_profile`, `CraftPlayer.refreshPlayer` | P3 |
| Multiverse | Rust multi-world create/unload/load, portal events | P4 |
| DiscordSRV | log4j-core, console appender | P4 |
| simple-voice-chat | plugin channels in config+play, own UDP | P4 |
| WorldEdit / WorldGuard | extend existing WE shim (tile/entity NBT, biomes) | P5 |
| FAWE | new shim + bulk section natives | P5 |
| Citizens | shim + Rust NPC player entity | P5 |

Every internals plugin must ship a 26.4.1 build; never fake the version string.

## Phases

- **P0** measurement spike: vanilla bootstrap time/RAM, packet decode/encode cost, id table diff vs pumpkin-data, plugin reflection targets. Exit: <= 250 MB extra RSS.
- **P1** seam, netq, Mojang jar, hollow chain, byte pipeline: PacketEvents, Grim enables.
- **P2** codecs, registries, object pipeline: ProtocolLib, TAB, DecentHolograms; golden round-trip test.
- **P3** Craft facade breadth driven by the NMS usage scanner: EssentialsX providers, SkinsRestorer.
- **P4** API gaps: Multiverse, DiscordSRV, voice chat, blocked-ops triage.
- **P5** adapters: WorldEdit, FAWE, Citizens.
- **P6** hardening: batching, GC choice, Via-API shim for client versions, soak test.

## Work packages

| WP | Scope | Files | Depends |
|---|---|---|---|
| WP1 | core interception seam + inject APIs + mock tests | `pumpkin-core/src/net/java/{intercept.rs,mod.rs,pending.rs,outgoing.rs}`, `plugin/mod.rs`, `plugin/api/context.rs` | spec |
| WP2 | netq + natives | `rzmc-plugin-host/src/{netq.rs,natives.rs,lib.rs}` | spec |
| WP3 | Mojang fetch, EULA, jar scan, NmsPatcher, mode select, two-root compile | `rzmc-plugin-host/src/{mojang.rs,scan.rs,toolchain.rs,jvm.rs}`, `java/tools/**` | - |
| WP4 | Java net layer (byte mode) | `java/bridge-nms/src/dev/rzmc/bridge/net/**` | spec, WP3 |
| WP5 | VanillaBoot, registries from snapshot, codecs, lazy decode, golden harness | `java/bridge-nms/.../nms/**`, `addons/rzmc-bukkit/src/ops/nms_registry.rs` | WP3 |
| WP6 | hollow objects, mirror, Craft facade, PaperAdventure; Rust mirror + entity id allocator | `java/bridge-nms/src/org/bukkit/craftbukkit/**`, `addons/rzmc-bukkit/src/mirror.rs` | WP3, WP5 |
| WP7 | add-on glue: interceptor impl + lifecycle | `addons/rzmc-bukkit/src/{net.rs,lib.rs}` | WP1, WP2 |
| WP8 | library migration (netty 4.2.19, authlib 13.0.85, DFU 11.0.22, log4j-core 2.26) + log4j console appender | `java/bridge/src/dev/rzmc/bridge/{RzmcProfile,RzmcConsole}.java` etc. | - |
| WP9 | TAB migration, stub removal | `java/bridge/src/net/minecraft/**`, `NmsBridge.java`, `ops/nms.rs` | WP4-6 |
| WP10 | API features: refresh_profile, plugin channels, multi-world, blocked ops | `addons/rzmc-bukkit/src/ops/{player,world,server}.rs`, bridge Java | - |
| WP11a | WorldEdit shim extension + FAWE adapter + bulk natives | `java/bridge/resources/shims/**`, `ops/block.rs` | WP5 |
| WP11b | Citizens shim + Rust NPC entity | `shims/citizens/**`, `pumpkin-core/src/entity/npc/**` | WP6 |
| WP12 | test infra: pinned plugin downloader, HeadlessMC scenarios, golden capture | `tools/`, `.cache/realclient/*.py`, `rzmc-plugin-host/tests/*`, `java/test-plugin/**` | - |
| WP13 | NMS usage scanner | `java/tools/NmsUsage.java` | WP3 |
