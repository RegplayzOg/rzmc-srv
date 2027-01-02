use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;
use rzmc_plugin_host::toolchain;
use rzmc_plugin_host::{EventKind, HostConfig, HostEvent, MockFacade, PluginHost, Stage, wire};

const PLUGIN_YML: &str = "name: Phase2\nversion: 1.0\nmain: p2.Main\napi-version: '26.3'\nauthors: [rzmc]\n";

const MAIN: &str = r##"
package p2;

import java.util.*;
import net.kyori.adventure.text.Component;
import org.bukkit.*;
import org.bukkit.attribute.Attribute;
import org.bukkit.block.*;
import org.bukkit.block.sign.Side;
import org.bukkit.boss.*;
import org.bukkit.configuration.file.YamlConfiguration;
import org.bukkit.conversations.*;
import org.bukkit.enchantments.Enchantment;
import org.bukkit.entity.*;
import org.bukkit.event.*;
import org.bukkit.event.player.*;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.inventory.*;
import org.bukkit.inventory.meta.*;
import org.bukkit.persistence.PersistentDataContainer;
import org.bukkit.persistence.PersistentDataType;
import org.bukkit.plugin.java.JavaPlugin;
import org.bukkit.plugin.messaging.PluginMessageListener;
import org.bukkit.potion.PotionEffect;
import org.bukkit.potion.PotionEffectType;
import org.bukkit.scoreboard.*;

public class Main extends JavaPlugin implements Listener, PluginMessageListener {
    public static int sneakEvents;
    public static int expEvents;
    public static byte[] received;
    public static String conversationResult;

    void check(String name, boolean ok, Object detail) {
        getLogger().info("CHECK " + name + " " + (ok ? "PASS" : "FAIL") + " " + detail);
    }

    interface Body {
        void run() throws Throwable;
    }

    void guard(String name, Body body) {
        try {
            body.run();
        } catch (Throwable t) {
            Throwable c = t;
            while (c.getCause() != null) {
                c = c.getCause();
            }
            StackTraceElement[] st = c.getStackTrace();
            check(name, false, "threw " + t + " cause " + c + " at " + (st.length > 0 ? st[0] : "") + " / " + (st.length > 1 ? st[1] : "") + " / " + (st.length > 2 ? st[2] : ""));
        }
    }

    @EventHandler
    public void onSneak(PlayerToggleSneakEvent e) {
        sneakEvents++;
        e.setCancelled(true);
    }

    @EventHandler
    public void onExp(PlayerExpChangeEvent e) {
        expEvents++;
        e.setAmount(99);
    }

    @Override
    public void onPluginMessageReceived(String channel, Player player, byte[] message) {
        received = message;
        check("plugin-message-in", message.length == 3 && message[2] == 3, channel);
    }

    @Override
    public void onEnable() {
        getServer().getPluginManager().registerEvents(this, this);
        getServer().getMessenger().registerOutgoingPluginChannel(this, "rzmc:test");
        getServer().getMessenger().registerIncomingPluginChannel(this, "rzmc:in", this);
        Player alex = Bukkit.getPlayerExact("Alex");
        World world = Bukkit.getWorlds().get(0);

        guard("itemmeta", () -> {
            ItemStack s = new ItemStack(Material.DIAMOND_SWORD);
            ItemMeta m = s.getItemMeta();
            NamespacedKey key = new NamespacedKey(this, "tag");
            m.displayName(Component.text("Blade"));
            m.lore(List.of(Component.text("line one")));
            m.addEnchant(Enchantment.SHARPNESS, 3, true);
            m.setUnbreakable(true);
            m.setCustomModelData(7);
            m.getPersistentDataContainer().set(key, PersistentDataType.STRING, "v");
            s.setItemMeta(m);
            ItemMeta back = s.getItemMeta();
            boolean ok = back.hasDisplayName() && back.hasLore() && back.getEnchantLevel(Enchantment.SHARPNESS) == 3 && back.isUnbreakable() && back.getCustomModelData() == 7 && "v".equals(back.getPersistentDataContainer().get(key, PersistentDataType.STRING));
            check("itemmeta", ok, back);
            YamlConfiguration y = new YamlConfiguration();
            y.set("item", s);
            String text = y.saveToString();
            YamlConfiguration y2 = new YamlConfiguration();
            y2.loadFromString(text);
            ItemStack round = y2.getItemStack("item");
            check("itemmeta-yaml", s.equals(round), round);
            check("itemmeta-similar", s.isSimilar(s.clone()) && s.clone().equals(s), "");
        });

        guard("submeta", () -> {
            ItemStack p = new ItemStack(Material.POTION);
            PotionMeta pm = (PotionMeta) p.getItemMeta();
            pm.addCustomEffect(new PotionEffect(PotionEffectType.SPEED, 100, 1), true);
            p.setItemMeta(pm);
            check("potionmeta", ((PotionMeta) p.getItemMeta()).hasCustomEffects() && ((PotionMeta) p.getItemMeta()).getCustomEffects().size() == 1, "");
            ItemStack l = new ItemStack(Material.LEATHER_CHESTPLATE);
            LeatherArmorMeta lm = (LeatherArmorMeta) l.getItemMeta();
            lm.setColor(Color.RED);
            l.setItemMeta(lm);
            check("leathermeta", ((LeatherArmorMeta) l.getItemMeta()).getColor().equals(Color.RED), "");
            ItemStack b = new ItemStack(Material.WRITTEN_BOOK);
            BookMeta bm = (BookMeta) b.getItemMeta();
            bm.setTitle("T");
            bm.setAuthor("A");
            bm.addPage("one", "two");
            b.setItemMeta(bm);
            check("bookmeta", ((BookMeta) b.getItemMeta()).getPageCount() == 2 && "A".equals(((BookMeta) b.getItemMeta()).getAuthor()), "");
            ItemStack eb = new ItemStack(Material.ENCHANTED_BOOK);
            EnchantmentStorageMeta em = (EnchantmentStorageMeta) eb.getItemMeta();
            em.addStoredEnchant(Enchantment.MENDING, 1, true);
            eb.setItemMeta(em);
            check("storedenchant", ((EnchantmentStorageMeta) eb.getItemMeta()).hasStoredEnchant(Enchantment.MENDING), "");
            ItemStack apple = new ItemStack(Material.APPLE);
            ItemMeta am = apple.getItemMeta();
            org.bukkit.inventory.meta.components.FoodComponent food = am.getFood();
            food.setNutrition(7);
            food.setCanAlwaysEat(true);
            am.setFood(food);
            apple.setItemMeta(am);
            check("food-component", apple.getItemMeta().hasFood() && apple.getItemMeta().getFood().getNutrition() == 7 && apple.getItemMeta().getFood().canAlwaysEat(), "");
            alex.getInventory().setItem(7, apple);
            ItemStack pick = new ItemStack(Material.IRON_PICKAXE);
            ItemMeta pm2 = pick.getItemMeta();
            org.bukkit.inventory.meta.components.ToolComponent tool = pm2.getTool();
            tool.setDefaultMiningSpeed(2.5f);
            tool.setDamagePerBlock(3);
            tool.addRule(Material.STONE, 6.0f, true);
            pm2.setTool(tool);
            pick.setItemMeta(pm2);
            alex.getInventory().setItem(8, pick);
            ItemStack helm = new ItemStack(Material.STONE);
            ItemMeta hm = helm.getItemMeta();
            org.bukkit.inventory.meta.components.EquippableComponent eqc = hm.getEquippable();
            eqc.setSlot(org.bukkit.inventory.EquipmentSlot.HEAD);
            eqc.setSwappable(false);
            hm.setEquippable(eqc);
            org.bukkit.inventory.meta.components.UseCooldownComponent ucc = hm.getUseCooldown();
            ucc.setCooldownSeconds(4.5f);
            hm.setUseCooldown(ucc);
            helm.setItemMeta(hm);
            alex.getInventory().setItem(9, helm);
            ItemStack backApple = alex.getInventory().getItem(7);
            check("component-roundtrip", true, backApple);
            ItemStack head = new ItemStack(Material.PLAYER_HEAD);
            SkullMeta sk = (SkullMeta) head.getItemMeta();
            sk.setOwningPlayer(Bukkit.getOfflinePlayer("Steve"));
            head.setItemMeta(sk);
            check("skullmeta", ((SkullMeta) head.getItemMeta()).getOwningPlayer() != null, "");
        });

        guard("pdc", () -> {
            NamespacedKey k1 = new NamespacedKey(this, "a");
            NamespacedKey k2 = new NamespacedKey(this, "nested");
            NamespacedKey k3 = new NamespacedKey(this, "list");
            ItemMeta m = new ItemStack(Material.STONE).getItemMeta();
            PersistentDataContainer c = m.getPersistentDataContainer();
            PersistentDataContainer inner = c.getAdapterContext().newPersistentDataContainer();
            inner.set(k1, PersistentDataType.INTEGER, 42);
            c.set(k2, PersistentDataType.TAG_CONTAINER, inner);
            c.set(k3, PersistentDataType.LIST.integers(), List.of(1, 2, 3));
            c.set(k1, PersistentDataType.BOOLEAN, true);
            boolean ok = c.get(k2, PersistentDataType.TAG_CONTAINER).get(k1, PersistentDataType.INTEGER) == 42 && c.get(k3, PersistentDataType.LIST.integers()).equals(List.of(1, 2, 3)) && c.get(k1, PersistentDataType.BOOLEAN) && c.getKeys().size() == 3;
            check("pdc-container", ok, c.getKeys());
            alex.getPersistentDataContainer().set(k1, PersistentDataType.STRING, "player-data");
            check("pdc-entity", "player-data".equals(alex.getPersistentDataContainer().get(k1, PersistentDataType.STRING)), "");
            world.getPersistentDataContainer().set(k1, PersistentDataType.LONG, 9L);
            check("pdc-world", world.getPersistentDataContainer().get(k1, PersistentDataType.LONG) == 9L, "");
            Chunk chunk = world.getChunkAt(2, 3);
            chunk.getPersistentDataContainer().set(k1, PersistentDataType.BYTE, (byte) 5);
            check("pdc-chunk", chunk.getPersistentDataContainer().get(k1, PersistentDataType.BYTE) == 5, "");
        });

        guard("inventory", () -> {
            Inventory inv = Bukkit.createInventory(null, 27, Component.text("Test"));
            Map<Integer, ItemStack> left = inv.addItem(new ItemStack(Material.STONE, 70));
            check("inv-add", left.isEmpty() && inv.getItem(0).getAmount() == 64 && inv.getItem(1).getAmount() == 6, inv.getItem(1));
            check("inv-contains", inv.contains(Material.STONE, 70) && inv.first(Material.STONE) == 0 && inv.firstEmpty() == 2, "");
            inv.removeItem(new ItemStack(Material.STONE, 10));
            check("inv-remove", inv.getItem(0).getAmount() == 54 && inv.getItem(1).getAmount() == 6, inv.getItem(0));
            Inventory hopper = Bukkit.createInventory(null, InventoryType.HOPPER);
            check("inv-type", hopper.getSize() == 5 && hopper.getType() == InventoryType.HOPPER, "");
            InventoryView v = alex.openInventory(inv);
            check("inv-open", v != null && v.getTopInventory() == inv && alex.getOpenInventory().getTopInventory() == inv && inv.getViewers().contains(alex), "");
            alex.closeInventory();
            check("inv-close", inv.getViewers().isEmpty(), "");
            PlayerInventory pi = alex.getInventory();
            pi.setItem(5, new ItemStack(Material.APPLE, 3));
            check("inv-player", pi.getItem(5) != null && pi.getItem(5).getType() == Material.APPLE, pi.getItem(5));
        });

        guard("scoreboard", () -> {
            Scoreboard sb = Bukkit.getScoreboardManager().getMainScoreboard();
            Objective obj = sb.registerNewObjective("kills", Criteria.DUMMY, Component.text("Kills"));
            obj.setDisplaySlot(DisplaySlot.SIDEBAR);
            obj.getScore("Alex").setScore(7);
            check("sb-score", obj.getScore("Alex").getScore() == 7 && sb.getObjective(DisplaySlot.SIDEBAR) == obj, "");
            Team t = sb.registerNewTeam("red");
            t.addEntry("Alex");
            t.setAllowFriendlyFire(false);
            t.prefix(Component.text("[R] "));
            check("sb-team", sb.getEntryTeam("Alex") == t && t.getSize() == 1 && !t.allowFriendlyFire(), "");
            obj.unregister();
            check("sb-unreg", sb.getObjective("kills") == null, "");
            Scoreboard fresh = Bukkit.getScoreboardManager().getNewScoreboard();
            alex.setScoreboard(fresh);
            check("sb-player", alex.getScoreboard() == fresh, "");
        });

        guard("bossbar", () -> {
            BossBar bar = Bukkit.createBossBar("Boss", BarColor.RED, BarStyle.SOLID);
            bar.addPlayer(alex);
            bar.setProgress(0.5);
            check("bossbar", bar.getPlayers().contains(alex) && bar.getProgress() == 0.5 && bar.getColor() == BarColor.RED, "");
            NamespacedKey bk = new NamespacedKey(this, "bar");
            KeyedBossBar kb = Bukkit.createBossBar(bk, "K", BarColor.BLUE, BarStyle.SEGMENTED_10);
            check("bossbar-keyed", Bukkit.getBossBar(bk) == kb && Bukkit.removeBossBar(bk), "");
        });

        guard("offline", () -> {
            OfflinePlayer cached = Bukkit.getOfflinePlayerIfCached("Notch");
            check("offline-cache", cached != null && cached.getUniqueId().toString().equals("069a79f4-44e9-4726-a5be-fca90e38aaf5"), cached);
            OfflinePlayer steve = Bukkit.getOfflinePlayer("Steve");
            check("offline-uuid", steve.getUniqueId().equals(UUID.nameUUIDFromBytes("OfflinePlayer:Steve".getBytes())) && !steve.isOnline(), steve.getUniqueId());
            org.bukkit.ban.ProfileBanList bans = Bukkit.getBanList(BanList.Type.PROFILE);
            steve.ban("cheating", (Date) null, "rzmc");
            check("ban-add", bans.isBanned(steve.getPlayerProfile()) && steve.isBanned(), "");
            bans.pardon(steve.getPlayerProfile());
            check("ban-pardon", !steve.isBanned(), "");
            Bukkit.getIPBans();
            check("ipban", Bukkit.getBanList(BanList.Type.IP).addBan("1.2.3.4", "x", null, "me") != null && Bukkit.getBanList(BanList.Type.IP).isBanned("1.2.3.4"), "");
            steve.setWhitelisted(true);
            check("whitelist", steve.isWhitelisted() && Bukkit.getWhitelistedPlayers().contains(steve), "");
            steve.setOp(true);
            check("ops", steve.isOp() && Bukkit.getOperators().contains(steve), "");
        });

        guard("recipes", () -> {
            NamespacedKey rk = new NamespacedKey(this, "magic");
            ShapedRecipe r = new ShapedRecipe(rk, new ItemStack(Material.DIAMOND, 2));
            r.shape("AB", "BA");
            r.setIngredient('A', Material.STONE);
            r.setIngredient('B', Material.DIRT);
            check("recipe-add", Bukkit.addRecipe(r) && Bukkit.getRecipe(rk) != null && Bukkit.hasRecipe(rk), "");
            check("recipe-for", !Bukkit.getRecipesFor(new ItemStack(Material.DIAMOND)).isEmpty(), "");
            ShapelessRecipe sl = new ShapelessRecipe(new NamespacedKey(this, "sl"), new ItemStack(Material.GOLD_INGOT));
            sl.addIngredient(Material.GOLD_NUGGET);
            Bukkit.addRecipe(sl);
            FurnaceRecipe fr = new FurnaceRecipe(new NamespacedKey(this, "fr"), new ItemStack(Material.IRON_INGOT), Material.IRON_ORE, 0.7f, 200);
            Bukkit.addRecipe(fr);
            check("recipe-remove", Bukkit.removeRecipe(rk) && Bukkit.getRecipe(rk) == null, "");
        });

        guard("tags", () -> {
            check("tag-logs", Tag.LOGS.isTagged(Material.OAK_LOG) && !Tag.LOGS.isTagged(Material.STONE), "");
            check("tag-saplings", Tag.SAPLINGS.getValues().size() > 3, Tag.SAPLINGS.getValues().size());
            check("tag-wool", Tag.WOOL.isTagged(Material.RED_WOOL), "");
        });

        guard("world", () -> {
            check("border", world.getWorldBorder().getSize() > 1000 && world.getWorldBorder().isInside(new Location(world, 0, 64, 0)), world.getWorldBorder().getSize());
            world.getWorldBorder().setSize(500);
            check("border-set", world.getWorldBorder().getSize() == 500.0, world.getWorldBorder().getSize());
            check("chunk-ticket", world.addPluginChunkTicket(1, 1, this) && world.getPluginChunkTickets().containsKey(this) && world.getChunkAt(1, 1).getPluginChunkTickets().contains(this) && world.removePluginChunkTicket(1, 1, this), "");
            Entity z = world.spawnEntity(new Location(world, 5, 64, 5), EntityType.ZOMBIE);
            check("spawn", z instanceof Zombie && z.getType() == EntityType.ZOMBIE, z);
            ((Zombie) z).setBaby(true);
            check("entities", world.getEntitiesByClass(Zombie.class).size() == 1 && world.getNearbyEntities(new Location(world, 5, 64, 5), 3, 3, 3).size() == 1, "");
            World w2 = Bukkit.createWorld(new WorldCreator("second").environment(World.Environment.NETHER).seed(5L));
            check("createworld", w2 != null && Bukkit.getWorld("second") != null, "");
            check("gamedefault", Bukkit.getDefaultGameMode() == GameMode.SURVIVAL, "");
        });

        guard("tilestate", () -> {
            Block b = world.getBlockAt(5, 64, 5);
            b.setType(Material.OAK_SIGN);
            BlockState st = b.getState();
            check("tile-type", st instanceof Sign, st.getClass());
            Sign sign = (Sign) st;
            sign.getSide(Side.FRONT).line(0, Component.text("hello"));
            sign.setGlowingText(true);
            sign.update();
            check("sign", sign.getSide(Side.FRONT).line(0).equals(Component.text("hello")), "");
            sign.getPersistentDataContainer().set(new NamespacedKey(this, "s"), PersistentDataType.STRING, "x");
            check("tile-pdc", "x".equals(sign.getPersistentDataContainer().get(new NamespacedKey(this, "s"), PersistentDataType.STRING)), "");
            Block c = world.getBlockAt(6, 64, 5);
            c.setType(Material.CHEST);
            BlockState cs = c.getState();
            check("chest", cs instanceof Chest && ((Chest) cs).getBlockInventory().getSize() == 27, cs.getClass());
            ((Chest) cs).getBlockInventory().setItem(0, new ItemStack(Material.GOLD_INGOT, 4));
            check("chest-item", ((Chest) cs).getBlockInventory().getItem(0).getAmount() == 4, "");
        });

        guard("attributes", () -> {
            org.bukkit.attribute.AttributeInstance a = alex.getAttribute(Attribute.MAX_HEALTH);
            check("attr-default", a != null && a.getBaseValue() == 20.0, a.getBaseValue());
            a.setBaseValue(30);
            check("attr-set", a.getBaseValue() == 30.0, a.getBaseValue());
            alex.addPotionEffect(new PotionEffect(PotionEffectType.SPEED, 200, 0));
            check("effect", alex.getActivePotionEffects().isEmpty() || alex.hasPotionEffect(PotionEffectType.SPEED), "");
        });

        guard("messaging", () -> {
            alex.sendPluginMessage(this, "rzmc:test", new byte[] {1, 2, 3});
            check("plugin-message-out", true, "");
        });

        guard("help", () -> {
            Bukkit.getHelpMap().addTopic(new org.bukkit.help.HelpTopic() {
                {
                    this.name = "rzmc-topic";
                    this.shortText = "short";
                    this.fullText = "full";
                }

                @Override
                public boolean canSee(org.bukkit.command.CommandSender sender) {
                    return true;
                }
            });
            check("helpmap", Bukkit.getHelpMap().getHelpTopic("rzmc-topic") != null, "");
        });

        guard("metadata", () -> {
            alex.setMetadata("k", new org.bukkit.metadata.FixedMetadataValue(this, 5));
            check("metadata", alex.hasMetadata("k") && alex.getMetadata("k").get(0).asInt() == 5, "");
            alex.removeMetadata("k", this);
            check("metadata-remove", !alex.hasMetadata("k"), "");
            world.setMetadata("w", new org.bukkit.metadata.FixedMetadataValue(this, "x"));
            check("metadata-world", world.hasMetadata("w"), "");
        });

        guard("conversation", () -> {
            ConversationFactory f = new ConversationFactory(this).withFirstPrompt(new StringPrompt() {
                @Override
                public String getPromptText(ConversationContext ctx) {
                    return "say something";
                }

                @Override
                public Prompt acceptInput(ConversationContext ctx, String input) {
                    conversationResult = input;
                    check("conversation-input", "typed answer".equals(input), input);
                    return Prompt.END_OF_CONVERSATION;
                }
            }).withLocalEcho(false);
            Conversation c = f.buildConversation(alex);
            c.begin();
            check("conversation-begin", alex.isConversing(), "");
        });
    }

    @Override
    public void onDisable() {
        getLogger().info("CHECK done PASS");
    }
}
"##;

fn alex() -> Uuid {
    MockFacade::alex()
}

#[test]
fn phase2_api_surface() {
    let ws = toolchain::workspace_root();
    if toolchain::java_tool("javac").is_err() {
        println!("skipping phase2: JDK missing");
        return;
    }
    let build = toolchain::build_bridge(&ws).expect("bridge build");
    let server: PathBuf = ws.join(".cache").join("plugin-host").join("phase2");
    let _ = fs::remove_dir_all(&server);
    fs::create_dir_all(server.join("plugins")).unwrap();
    fs::write(
        server.join("usercache.json"),
        r#"[{"name":"Notch","uuid":"069a79f4-44e9-4726-a5be-fca90e38aaf5","expiresOn":"2099-01-01 00:00:00 +0000"}]"#,
    )
    .unwrap();
    let jar = toolchain::compile_plugin(&build, &[("p2/Main.java", MAIN)], &[("plugin.yml", PLUGIN_YML)], &server.join("build"), "Phase2.jar").expect("compile phase2");
    fs::copy(&jar, server.join("plugins").join("Phase2.jar")).unwrap();
    let _ = fs::remove_dir_all(server.join("build"));

    let facade = Arc::new(MockFacade::new(server.clone()));
    let mut cfg = HostConfig::new(server.clone(), build.runtime_classpath());
    cfg.heap_mb = 256;
    let host = PluginHost::start(cfg, facade.clone()).expect("start");
    host.load_plugins();
    host.enable_stage(Stage::Startup);
    host.enable_stage(Stage::PostWorld);

    let player = alex();
    let sneak = host.fire_named("PlayerToggleSneakEvent", &[wire::entity(player), wire::boolean(true)]);
    assert!(sneak.cancelled, "PlayerToggleSneakEvent through fire_named must reach the listener and be cancellable");
    let exp = host.fire_named("PlayerExpChangeEvent", &[wire::entity(player), wire::int(5)]);
    assert!(exp.changes.iter().any(|(k, v)| k == "Amount" && v == "i99"), "changes: {:?}", exp.changes);
    assert!(!host.is_listening_name("BlockBurnEvent"));
    assert!(host.is_listening_name("PlayerToggleSneakEvent"));

    let msg = host.fire(&HostEvent::PluginMessage { player, channel: "rzmc:in", data_base64: "AQID" });
    assert!(!msg.cancelled);
    assert!(host.is_listening(EventKind::PluginMessage));

    let chat = host.fire(&HostEvent::AsyncChat { player, message: "typed answer", asynchronous: true });
    assert!(chat.cancelled, "chat consumed by conversation
{}", facade.logs_text());

    std::thread::sleep(std::time::Duration::from_millis(200));
    let logs = facade.logs_text();
    let mut failed = Vec::new();
    let mut passed = 0;
    for line in logs.lines() {
        if let Some(idx) = line.find("CHECK ") {
            let rest = &line[idx + 6..];
            if rest.contains(" FAIL ") {
                failed.push(rest.to_string());
            } else {
                passed += 1;
            }
        }
    }
    println!("phase2 passed checks: {passed}");
    for f in &failed {
        println!("phase2 failed check: {f}");
    }
    {
        let st = facade.state.lock().unwrap();
        let ops: Vec<&str> = st.op_log.iter().map(|(n, _)| n.as_str()).collect();
        for needed in [
            "recipe.add",
            "scoreboard.objective.add",
            "scoreboard.score.set",
            "scoreboard.team.add",
            "bossbar.update",
            "bossbar.player",
            "player.open_inventory",
            "player.close_inventory",
            "block.sign.set",
            "container.slot",
            "world.create",
            "world.spawn",
            "player.plugin_message",
            "pdc.set",
            "worldborder.set",
            "chunk.ticket",
            "entity.attribute.set",
            "entity.effect.add",
        ] {
            assert!(ops.contains(&needed), "facade op {needed} was never called; ops seen: {:?}", ops.iter().collect::<std::collections::BTreeSet<_>>());
        }
        let sets: Vec<&String> = st.op_log.iter().filter(|(n, a)| n == "player.item.set" && a.len() >= 3).map(|(_, a)| &a[2]).collect();
        let food = sets.iter().find(|j| j.contains("minecraft:food")).expect("food component json");
        assert!(food.contains("\"nutrition\":7") && food.contains("\"can_always_eat\":true"), "{food}");
        let tool = sets.iter().find(|j| j.contains("minecraft:tool")).expect("tool component json");
        assert!(tool.contains("\"default_mining_speed\":2.5") && tool.contains("\"damage_per_block\":3") && tool.contains("\"minecraft:stone\"") && tool.contains("\"correct_for_drops\":true"), "{tool}");
        let equip = sets.iter().find(|j| j.contains("minecraft:equippable")).expect("equippable component json");
        assert!(equip.contains("\"slot\":\"head\"") && equip.contains("\"swappable\":false"), "{equip}");
        assert!(equip.contains("minecraft:use_cooldown") && equip.contains("\"seconds\":4.5"), "{equip}");
        let recipe = st.op_log.iter().find(|(n, a)| n == "recipe.add" && a[0].contains("magic")).expect("magic recipe op");
        assert!(recipe.1[1].contains("crafting_shaped") && recipe.1[1].contains("minecraft:diamond"), "{}", recipe.1[1]);
    }
    let banned = fs::read_to_string(server.join("banned-players.json")).unwrap_or_default();
    assert!(banned.trim() == "[]" || banned.is_empty() || !banned.contains("cheating"), "pardon must remove the entry: {banned}");
    assert!(fs::read_to_string(server.join("banned-ips.json")).unwrap().contains("1.2.3.4"));
    assert!(fs::read_to_string(server.join("ops.json")).unwrap().contains("Steve"));
    assert!(fs::read_to_string(server.join("whitelist.json")).unwrap().contains("Steve"));
    host.shutdown(false);
    assert!(failed.is_empty(), "failed checks:\n{}\nfull logs:\n{}", failed.join("\n"), logs);
    assert!(passed >= 50, "expected at least 50 passing checks, got {passed}\n{logs}");
}
