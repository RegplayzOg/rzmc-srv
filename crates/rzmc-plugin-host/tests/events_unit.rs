use uuid::Uuid;
use rzmc_plugin_host::{EventKind, HostEvent, InteractAction};

#[test]
fn event_name_table_is_complete() {
    assert_eq!(EventKind::NAMES.len(), EventKind::COUNT);
    assert_eq!(EventKind::PluginMessage.index(), EventKind::COUNT - 1);
    assert_eq!(EventKind::CreatureSpawn.index(), EventKind::COUNT - 2);
    assert_eq!(EventKind::NAMES[EventKind::PlayerMove.index()], "PlayerMove");
}

#[test]
fn args_carry_positions_and_ids() {
    let id = Uuid::from_u128(5);
    let ev = HostEvent::BlockPlace { player: id, world: "world", pos: [1, 2, 3], state: 9, against: [1, 1, 3], item: "minecraft:stone" };
    let a = ev.args();
    assert_eq!(a.kind, EventKind::BlockPlace);
    assert_eq!(a.id, id);
    assert_eq!(a.a, "world");
    assert_eq!(a.b, "minecraft:stone");
    assert_eq!(a.ints, vec![1, 2, 3, 9, 1, 1, 3]);
    let mv = HostEvent::PlayerMove { player: id, world: "w", from: [0.0; 5], to: [1.0; 5] };
    assert_eq!(mv.args().doubles.len(), 10);
    let it = HostEvent::PlayerInteract { player: id, world: "w", pos: [0, 0, 0], action: InteractAction::RightClickBlock, face: 1, item: "" };
    assert_eq!(it.args().ints[3], 3);
}

#[test]
fn jvm_flags_follow_the_plan() {
    let cfg = rzmc_plugin_host::jvm::JvmConfig { java_home: None, classpath: vec![], heap_mb: 192, extra_args: vec![], server_dir: std::path::PathBuf::from(".") };
    let f = rzmc_plugin_host::jvm::flags(&cfg);
    for needed in ["-XX:+UseSerialGC", "-XX:TieredStopAtLevel=1", "-Xss256k", "-XX:ReservedCodeCacheSize=32m", "-Xmx192m"] {
        assert!(f.iter().any(|x| x == needed), "missing {needed}");
    }
}

#[test]
fn event_table_covers_the_api() {
    use rzmc_plugin_host::event_table::EVENT_TABLE;
    assert!(EVENT_TABLE.len() > 400, "{}", EVENT_TABLE.len());
    for needed in ["PlayerJoinEvent", "BlockBreakEvent", "EntityDeathEvent", "InventoryClickEvent", "PlayerToggleSneakEvent", "AsyncChatEvent", "ChunkLoadEvent", "PlayerBucketEmptyEvent"] {
        assert!(EVENT_TABLE.iter().any(|e| e.name == needed), "missing {needed}");
    }
    assert!(EVENT_TABLE.iter().filter(|e| e.documented).count() > 100);
    assert!(EVENT_TABLE.iter().all(|e| !e.hook.is_empty() && e.class.ends_with(e.name)));
}

#[test]
fn wire_encoding_matches_the_java_decoder_contract() {
    use rzmc_plugin_host::wire;
    let id = Uuid::from_u128(0x1111);
    assert_eq!(wire::int(3), "i3");
    assert_eq!(wire::boolean(true), "z1");
    assert_eq!(wire::entity(id), format!("E{id}"));
    assert_eq!(wire::block("w", 1, 2, 3), "Bw|1|2|3");
    assert_eq!(wire::location("w", 1.5, 2.0, 3.0, 90.0, 0.0), "Lw|1.5|2|3|90|0");
    assert_eq!(wire::list(&[wire::int(1), wire::string("a\"b")]), "A[\"i1\",\"sa\\\"b\"]");
}
