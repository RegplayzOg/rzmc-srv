import java.io.File;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.Enumeration;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.stream.Collectors;

public final class EventTable {
    private static final Map<String, String> HOOKS = new TreeMap<>();

    static {
        String[] h = {
            "BlockBreakEvent|block break accepted by the player interaction manager, before the block is removed and drops are rolled",
            "BlockPlaceEvent|block item use passed placement validation, before the state is committed",
            "BlockBurnEvent|fire burns a block away during the fire tick",
            "BlockIgniteEvent|any ignition source (flint, lava, lightning, fire spread, fireball) before the fire block is placed",
            "BlockSpreadEvent|grass, mycelium, fire, vine or mushroom spread random tick before the target state is set",
            "BlockFromToEvent|liquid flow and dragon egg teleport before the target block is changed",
            "BlockPhysicsEvent|neighbour update on a block, before the shape or support check applies",
            "BlockRedstoneEvent|redstone power level change on a wire, torch, lamp or repeater",
            "BlockExplodeEvent|non-entity explosion (bed, respawn anchor) before blocks are destroyed",
            "BlockGrowEvent|crop, stem, cactus, sugar cane and nether wart growth random tick",
            "BlockFadeEvent|ice, snow, fire, coral, farmland fading random tick",
            "BlockFormEvent|snow, ice, concrete powder, obsidian forming",
            "BlockPistonExtendEvent|piston extension decision, before blocks are moved",
            "BlockPistonRetractEvent|piston retraction decision, before blocks are pulled",
            "BlockDispenseEvent|dispenser or dropper fires, before the item leaves the container",
            "BlockMultiPlaceEvent|multi-block placement (bed, door, double plant) after validation",
            "LeavesDecayEvent|leaf block random tick decides to decay",
            "SignChangeEvent|sign edit packet accepted, before text is stored",
            "NotePlayEvent|note block played by interaction or redstone",
            "EntityDeathEvent|living entity health reaches zero, after death damage source is known and drops are computed",
            "EntityDamageEvent|any damage application, after armor and effect modifiers are computed",
            "EntityDamageByEntityEvent|damage with an attacker or projectile owner",
            "EntityDamageByBlockEvent|damage from a block source (cactus, magma, berry bush)",
            "EntityExplodeEvent|entity explosion (creeper, tnt, fireball) before blocks are destroyed",
            "EntityTargetEvent|mob target goal selects, changes or loses a target",
            "EntityTargetLivingEntityEvent|mob target goal selects a living target",
            "EntityChangeBlockEvent|entity modifies a block (enderman, sheep eating grass, falling block landing, farmland trample)",
            "EntityTeleportEvent|non-player entity teleports (enderman, shulker, chorus, command)",
            "EntityShootBowEvent|bow or crossbow release, before the projectile entity exists",
            "ProjectileLaunchEvent|projectile entity added from a launch",
            "ProjectileHitEvent|projectile collides with a block or entity",
            "PotionSplashEvent|splash or lingering potion shatters",
            "EntityRegainHealthEvent|heal from saturation, potion, regeneration or direct heal",
            "EntityPotionEffectEvent|mob effect instance added, changed, removed or expired",
            "FoodLevelChangeEvent|hunger or saturation change on a player",
            "EntityPickupItemEvent|living entity touches an item entity",
            "EntityDropItemEvent|entity drops an item through its own logic (chicken eggs, sheep wool)",
            "ItemSpawnEvent|item entity added to a level",
            "CreeperPowerEvent|lightning charges a creeper",
            "EntityBreedEvent|animal breeding produces a baby",
            "EntityTameEvent|tame success on an animal",
            "EntityCombustEvent|entity set on fire",
            "SheepDyeWoolEvent|sheep dyed by dye item",
            "VillagerAcquireTradeEvent|villager gains a new trade offer",
            "VillagerCareerChangeEvent|villager profession change",
            "PlayerInteractEntityEvent|use-entity packet accepted",
            "PlayerInteractAtEntityEvent|use-entity-at packet accepted",
            "PlayerItemConsumeEvent|item use finishes for food, potion, milk",
            "PlayerDropItemEvent|drop-item action accepted",
            "PlayerRespawnEvent|respawn decision made, before the player entity is recreated",
            "PlayerKickEvent|connection kicked by the server, before disconnect",
            "PlayerGameModeChangeEvent|game mode change request accepted",
            "PlayerToggleSneakEvent|sneak input state change",
            "PlayerToggleSprintEvent|sprint input state change",
            "PlayerToggleFlightEvent|flying ability toggle",
            "PlayerChangedWorldEvent|player moved to a different level",
            "PlayerBucketEmptyEvent|bucket empties into the world",
            "PlayerBucketFillEvent|bucket fills from the world",
            "PlayerBedEnterEvent|bed use accepted",
            "PlayerBedLeaveEvent|bed leave action",
            "PlayerEditBookEvent|book signing or editing packet",
            "PlayerFishEvent|fishing hook state change",
            "PlayerExpChangeEvent|experience orb pickup or direct change",
            "PlayerLevelChangeEvent|experience level change",
            "PlayerAdvancementDoneEvent|advancement completed",
            "PlayerStatisticIncrementEvent|statistic increment",
            "PlayerSwapHandItemsEvent|swap-hands action",
            "PlayerItemHeldEvent|hotbar slot change",
            "PlayerResourcePackStatusEvent|resource pack response packet",
            "PlayerCommandSendEvent|command tree about to be sent to a client",
            "PlayerRegisterChannelEvent|client registers a plugin channel",
            "PlayerUnregisterChannelEvent|client unregisters a plugin channel",
            "PlayerShearEntityEvent|shears used on an entity",
            "PlayerArmorStandManipulateEvent|armor stand equipment interaction",
            "PlayerPortalEvent|player enters a nether or end portal, before destination is resolved",
            "PlayerVelocityEvent|server sends velocity to a player",
            "PlayerAnimationEvent|arm swing packet",
            "PlayerPickupArrowEvent|arrow pickup",
            "PlayerLocaleChangeEvent|client settings packet changes locale",
            "PlayerJoinEvent|play connection established after login handling",
            "PlayerQuitEvent|connection closing, before the player is removed",
            "InventoryClickEvent|container click packet, before the click is applied",
            "InventoryDragEvent|container drag packet",
            "InventoryCloseEvent|container closed by client or server",
            "InventoryOpenEvent|container about to be opened for a player",
            "InventoryMoveItemEvent|hopper or dropper moves an item between containers",
            "InventoryPickupItemEvent|hopper picks up an item entity",
            "CraftItemEvent|crafting result taken",
            "PrepareItemCraftEvent|crafting grid contents changed",
            "PrepareAnvilEvent|anvil inputs changed",
            "PrepareSmithingEvent|smithing inputs changed",
            "FurnaceBurnEvent|furnace consumes fuel",
            "FurnaceSmeltEvent|furnace finishes an item",
            "FurnaceExtractEvent|player takes furnace output",
            "BrewEvent|brewing stand finishes a cycle",
            "EnchantItemEvent|enchanting table result accepted",
            "PrepareItemEnchantEvent|enchanting table offers computed",
            "TradeSelectEvent|merchant trade selected",
            "ChunkLoadEvent|chunk reaches the loaded state",
            "ChunkUnloadEvent|chunk about to be unloaded",
            "ChunkPopulateEvent|chunk feature population finished",
            "WorldInitEvent|level object created before spawn preparation",
            "WorldLoadEvent|level fully loaded",
            "WorldUnloadEvent|level about to unload",
            "WorldSaveEvent|level save finished",
            "WeatherChangeEvent|rain state change",
            "ThunderChangeEvent|thunder state change",
            "LightningStrikeEvent|lightning bolt entity added",
            "StructureGrowEvent|sapling or mushroom grows into a structure",
            "SpawnChangeEvent|world spawn changed",
            "PortalCreateEvent|portal frame created by ignition or an entity",
            "ServerCommandEvent|console command line submitted",
            "RemoteServerCommandEvent|rcon command line submitted",
            "PluginEnableEvent|plugin enabled by the plugin manager",
            "PluginDisableEvent|plugin disabled by the plugin manager",
            "ServiceRegisterEvent|service registered in the services manager",
            "ServiceUnregisterEvent|service unregistered in the services manager",
            "MapInitializeEvent|map item data loaded",
            "ServerListPingEvent|status request answered",
            "PaperServerListPingEvent|status request answered with Paper's extended fields",
            "VehicleEnterEvent|entity mounts a vehicle",
            "VehicleExitEvent|entity dismounts a vehicle",
            "VehicleDamageEvent|vehicle damaged",
            "VehicleDestroyEvent|vehicle destroyed",
            "VehicleMoveEvent|vehicle position changed",
            "HangingBreakEvent|painting or item frame removed",
            "HangingPlaceEvent|painting or item frame placed",
            "SpawnerSpawnEvent|spawner creates a mob",
            "ItemMergeEvent|two item entities merge",
            "EntityMountEvent|entity mounts another entity",
            "EntityDismountEvent|entity dismounts",
            "AsyncChatEvent|chat packet handled off the main thread",
            "AsyncTabCompleteEvent|tab completion request handled asynchronously",
            "ServerTickStartEvent|start of every server tick",
            "ServerTickEndEvent|end of every server tick",
            "PlayerJumpEvent|jump input from a player on the ground",
            "PlayerElytraBoostEvent|firework boosts elytra flight",
            "EntityRemoveFromWorldEvent|entity removed from a level",
            "EntityAddToWorldEvent|entity added to a level",
            "BlockDestroyEvent|block destroyed by non-player source",
            "TNTPrimeEvent|tnt block primed"
        };
        for (String e : h) {
            int i = e.indexOf('|');
            HOOKS.put(e.substring(0, i), e.substring(i + 1));
        }
    }

    static String area(String fqcn) {
        if (fqcn.startsWith("org.bukkit.event.")) {
            String rest = fqcn.substring("org.bukkit.event.".length());
            return rest.substring(0, rest.indexOf('.'));
        }
        String[] p = fqcn.split("[.]");
        for (int i = 0; i < p.length; i++) {
            if (p[i].equals("event") && i + 1 < p.length - 1) {
                return p[i + 1];
            }
        }
        return p.length > 2 ? p[p.length - 2] : "misc";
    }

    static String humanize(String simple) {
        String s = simple.endsWith("Event") ? simple.substring(0, simple.length() - 5) : simple;
        return s.replaceAll("([a-z0-9])([A-Z])", "$1 $2").toLowerCase();
    }

    static String sig(Class<?> c) {
        Constructor<?> best = null;
        for (Constructor<?> k : c.getConstructors()) {
            if (k.isAnnotationPresent(Deprecated.class)) {
                continue;
            }
            if (best == null || k.getParameterCount() > best.getParameterCount()) {
                best = k;
            }
        }
        if (best == null) {
            for (Constructor<?> k : c.getConstructors()) {
                if (best == null || k.getParameterCount() > best.getParameterCount()) {
                    best = k;
                }
            }
        }
        if (best == null) {
            return "";
        }
        return Arrays.stream(best.getParameterTypes()).map(Class::getSimpleName).collect(Collectors.joining(","));
    }

    public static void main(String[] args) throws Exception {
        File api = new File(args[0]);
        Path out = Path.of(args[1]);
        List<String> names = new ArrayList<>();
        try (JarFile jf = new JarFile(api)) {
            Enumeration<JarEntry> en = jf.entries();
            while (en.hasMoreElements()) {
                String n = en.nextElement().getName();
                if (n.endsWith(".class") && !n.contains("$") && (n.startsWith("org/bukkit/event/") || n.contains("/event/"))) {
                    names.add(n.substring(0, n.length() - 6).replace('/', '.'));
                }
            }
        }
        Class<?> eventBase = Class.forName("org.bukkit.event.Event");
        Class<?> cancellable = Class.forName("org.bukkit.event.Cancellable");
        List<String[]> rows = new ArrayList<>();
        for (String n : names) {
            Class<?> c;
            try {
                c = Class.forName(n, false, EventTable.class.getClassLoader());
            } catch (Throwable t) {
                continue;
            }
            if (!eventBase.isAssignableFrom(c) || Modifier.isAbstract(c.getModifiers()) || c.isInterface()) {
                continue;
            }
            boolean hasHandlers = false;
            for (Method m : c.getMethods()) {
                if (m.getName().equals("getHandlerList") && Modifier.isStatic(m.getModifiers())) {
                    hasHandlers = true;
                }
            }
            if (!hasHandlers) {
                continue;
            }
            String simple = c.getSimpleName();
            String hook = HOOKS.get(simple);
            String a = area(n);
            if (hook == null) {
                hook = a + " subsystem: " + humanize(simple);
            }
            rows.add(new String[] {n, simple, cancellable.isAssignableFrom(c) ? "1" : "0", a, sig(c), hook, HOOKS.containsKey(simple) ? "1" : "0"});
        }
        rows.sort(Comparator.comparing((String[] r) -> r[3]).thenComparing(r -> r[1]));
        StringBuilder sb = new StringBuilder();
        for (String[] r : rows) {
            sb.append(String.join("\t", r)).append('\n');
        }
        Files.writeString(out, sb.toString());
    }
}
