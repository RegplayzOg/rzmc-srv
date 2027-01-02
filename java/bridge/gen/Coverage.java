import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

public final class Coverage {
    private static final String[][] PAIRS = {
        {"org.bukkit.Server", "org.bukkit.craftbukkit.CraftServer"},
        {"org.bukkit.World", "dev.rzmc.bridge.RzmcWorld"},
        {"org.bukkit.entity.Player", "dev.rzmc.bridge.RzmcPlayer"},
        {"org.bukkit.entity.LivingEntity", "dev.rzmc.bridge.RzmcLivingEntity"},
        {"org.bukkit.entity.Entity", "dev.rzmc.bridge.RzmcEntity"},
        {"org.bukkit.OfflinePlayer", "dev.rzmc.bridge.Lists$Offline"},
        {"org.bukkit.block.Block", "dev.rzmc.bridge.RzmcBlock"},
        {"org.bukkit.block.BlockState", "dev.rzmc.bridge.RzmcBlockState"},
        {"org.bukkit.Chunk", "dev.rzmc.bridge.RzmcChunk"},
        {"org.bukkit.command.ConsoleCommandSender", "dev.rzmc.bridge.RzmcConsole"},
        {"org.bukkit.inventory.Inventory", "dev.rzmc.bridge.RzmcInventory"},
        {"org.bukkit.inventory.PlayerInventory", "dev.rzmc.bridge.RzmcPlayerInventory"},
        {"org.bukkit.inventory.meta.ItemMeta", "dev.rzmc.bridge.RzmcItemMeta"},
        {"org.bukkit.inventory.ItemFactory", "dev.rzmc.bridge.RzmcItemFactory"},
        {"org.bukkit.inventory.ItemStack", "dev.rzmc.bridge.RzmcItemStack"},
        {"org.bukkit.persistence.PersistentDataContainer", "dev.rzmc.bridge.RzmcPdc"},
        {"org.bukkit.scoreboard.ScoreboardManager", "dev.rzmc.bridge.Scoreboards$Manager"},
        {"org.bukkit.scoreboard.Scoreboard", "dev.rzmc.bridge.Scoreboards$Board"},
        {"org.bukkit.scoreboard.Objective", "dev.rzmc.bridge.Scoreboards$Obj"},
        {"org.bukkit.scoreboard.Team", "dev.rzmc.bridge.Scoreboards$Tm"},
        {"org.bukkit.scoreboard.Score", "dev.rzmc.bridge.Scoreboards$Sc"},
        {"org.bukkit.boss.KeyedBossBar", "dev.rzmc.bridge.Extras$Bar"},
        {"org.bukkit.help.HelpMap", "dev.rzmc.bridge.Extras$HelpMapImpl"},
        {"org.bukkit.attribute.AttributeInstance", "dev.rzmc.bridge.LivingOps$RzmcAttribute"},
        {"org.bukkit.plugin.PluginManager", "dev.rzmc.bridge.RzmcPluginManager"},
        {"org.bukkit.scheduler.BukkitScheduler", "dev.rzmc.bridge.RzmcScheduler"},
        {"io.papermc.paper.threadedregions.scheduler.GlobalRegionScheduler", "dev.rzmc.bridge.RzmcScheduler$Global"},
        {"io.papermc.paper.threadedregions.scheduler.AsyncScheduler", "dev.rzmc.bridge.RzmcScheduler$Async"},
        {"io.papermc.paper.threadedregions.scheduler.RegionScheduler", "dev.rzmc.bridge.RzmcScheduler$Region"},
        {"io.papermc.paper.threadedregions.scheduler.EntityScheduler", "dev.rzmc.bridge.RzmcScheduler$EntityHolder"},
        {"org.bukkit.UnsafeValues", "dev.rzmc.bridge.RzmcUnsafe"},
        {"io.papermc.paper.InternalAPIBridge", "dev.rzmc.bridge.RzmcApiBridge"},
        {"io.papermc.paper.ServerBuildInfo", "dev.rzmc.bridge.RzmcBuildInfo"},
        {"io.papermc.paper.registry.RegistryAccess", "dev.rzmc.bridge.RzmcRegistryAccess"},
        {"org.bukkit.Registry", "dev.rzmc.bridge.Registries$Impl"},
    };

    private static Map<String, String> kinds = new LinkedHashMap<>();

    private static Map<String, Method> abstractMethods(Class<?> iface) {
        Map<String, Method> abs = new LinkedHashMap<>();
        for (Method m : iface.getMethods()) {
            boolean wanted = iface.isInterface() ? Modifier.isAbstract(m.getModifiers()) : !Modifier.isFinal(m.getModifiers()) && m.getDeclaringClass() == iface;
            if (wanted && !Modifier.isStatic(m.getModifiers()) && !(iface.isInterface() && m.getName().equals("clone"))) {
                abs.putIfAbsent(m.getName() + Arrays.toString(m.getParameterTypes()), m);
            }
        }
        return abs;
    }

    private static Class<?> load(String name) throws Exception {
        return Class.forName(name, false, Coverage.class.getClassLoader());
    }

    public static void main(String[] args) throws Exception {
        String idx = System.getProperty("rzmc.gen");
        if (idx != null && Files.isRegularFile(Path.of(idx))) {
            for (String line : Files.readAllLines(Path.of(idx))) {
                String[] p = line.split(" ");
                if (p.length >= 3) {
                    String first = p[0].split("[+]")[0];
                    String simple = first.substring(first.lastIndexOf('.') + 1);
                    kinds.put("Gen" + simple, p[2]);
                }
            }
        }
        StringBuilder sb = new StringBuilder();
        sb.append("| Interface | Abstract methods | Implemented in Java | Forwarded to the facade (op by name) | Soft default | Throws UnsupportedOperationException |\n|---|---|---|---|---|---|\n");
        int total = 0;
        int tj = 0;
        int tf = 0;
        int ts = 0;
        int tt = 0;
        for (String[] pair : PAIRS) {
            Class<?> iface = load(pair[0]);
            Map<String, Method> abs = abstractMethods(iface);
            Class<?> c = load(pair[1]);
            int java = 0;
            int fwd = 0;
            int soft = 0;
            int thr = 0;
            for (Method m : abs.values()) {
                Method found = null;
                try {
                    found = c.getMethod(m.getName(), m.getParameterTypes());
                } catch (NoSuchMethodException e) {
                }
                if (found == null || Modifier.isAbstract(found.getModifiers())) {
                    thr++;
                    continue;
                }
                String decl = found.getDeclaringClass().getSimpleName();
                if (found.getDeclaringClass().getName().startsWith("dev.rzmc.bridge.gen.")) {
                    String k = kinds.getOrDefault(decl, "throw");
                    if (k.equals("forward")) {
                        fwd++;
                    } else if (k.equals("soft")) {
                        soft++;
                    } else {
                        thr++;
                    }
                } else {
                    java++;
                }
            }
            total += abs.size();
            tj += java;
            tf += fwd;
            ts += soft;
            tt += thr;
            sb.append("| ").append(iface.getName()).append(" | ").append(abs.size()).append(" | ").append(java).append(" | ").append(fwd).append(" | ").append(soft).append(" | ").append(thr).append(" |\n");
        }
        Class<?> entity = load("org.bukkit.entity.Entity");
        Class<?> living = load("org.bukkit.entity.LivingEntity");
        Set<Class<?>> entityIfaces = new LinkedHashSet<>();
        Class<?> entityType = load("org.bukkit.entity.EntityType");
        for (Object t : entityType.getEnumConstants()) {
            Object c = entityType.getMethod("getEntityClass").invoke(t);
            if (c instanceof Class<?> cc && cc != entity && cc != living && entity.isAssignableFrom(cc)) {
                entityIfaces.add(cc);
            }
        }
        Set<String> seen = new LinkedHashSet<>();
        for (Class<?> ei : entityIfaces) {
            for (Method m : ei.getMethods()) {
                if (Modifier.isAbstract(m.getModifiers()) && !Modifier.isStatic(m.getModifiers()) && !m.getDeclaringClass().isAssignableFrom(living) && !m.getDeclaringClass().isAssignableFrom(entity)) {
                    seen.add(m.getDeclaringClass().getName() + "#" + m.getName() + Arrays.toString(m.getParameterTypes()));
                }
            }
        }
        sb.append("| Entity sub-interfaces (").append(entityIfaces.size()).append(" EntityType interfaces, Proxy: Entity and LivingEntity methods through RzmcEntity, the rest forwarded as entity.call) | ").append(seen.size()).append(" | 0 | ").append(seen.size()).append(" | 0 | 0 |\n");
        total += seen.size();
        tf += seen.size();
        Class<?> material = load("org.bukkit.Material");
        Class<?> tiles = load("dev.rzmc.bridge.TileStates");
        Method tileFor = tiles.getDeclaredMethod("interfaceFor", material);
        tileFor.setAccessible(true);
        Set<String> tileIfaces = new LinkedHashSet<>();
        for (Object m : material.getEnumConstants()) {
            Object n = tileFor.invoke(null, m);
            if (n != null) {
                tileIfaces.add((String) n);
            }
        }
        Class<?> blockState = load("org.bukkit.block.BlockState");
        Set<String> tileMethods = new LinkedHashSet<>();
        for (String ti : tileIfaces) {
            try {
                for (Method m : load("org.bukkit.block." + ti).getMethods()) {
                    if (Modifier.isAbstract(m.getModifiers()) && !Modifier.isStatic(m.getModifiers()) && !m.getDeclaringClass().isAssignableFrom(blockState)) {
                        tileMethods.add(m.getDeclaringClass().getName() + "#" + m.getName() + Arrays.toString(m.getParameterTypes()));
                    }
                }
            } catch (ClassNotFoundException e) {
            }
        }
        sb.append("| BlockState / TileState sub-interfaces (").append(tileIfaces.size()).append(" block entity interfaces; Sign, Container and PDC in Java, the rest block.call) | ").append(tileMethods.size()).append(" | 0 | ").append(tileMethods.size()).append(" | 0 | 0 |\n");
        total += tileMethods.size();
        tf += tileMethods.size();
        Set<String> metaMethods = new LinkedHashSet<>();
        Set<String> inherited = new LinkedHashSet<>();
        for (String bn : new String[] {"org.bukkit.inventory.meta.ItemMeta", "org.bukkit.inventory.meta.Damageable", "org.bukkit.inventory.meta.Repairable"}) {
            for (Method m : load(bn).getMethods()) {
                inherited.add(m.getName() + Arrays.toString(m.getParameterTypes()));
            }
        }
        List<String> metaIfaces = new ArrayList<>();
        String metas = System.getProperty("rzmc.metas");
        if (metas != null) {
            metaIfaces.addAll(Files.readAllLines(Path.of(metas)));
        }
        for (String mi : metaIfaces) {
            if (mi.isBlank()) {
                continue;
            }
            for (Method m : load(mi.trim()).getMethods()) {
                String k = m.getName() + Arrays.toString(m.getParameterTypes());
                if (Modifier.isAbstract(m.getModifiers()) && !Modifier.isStatic(m.getModifiers()) && !inherited.contains(k) && !m.getName().equals("clone")) {
                    metaMethods.add(m.getDeclaringClass().getName() + "#" + k);
                }
            }
        }
        sb.append("| ItemMeta sub-interfaces (").append(metaIfaces.size()).append(" generated Meta classes, property bag with special handling for enchants, effects, pages, patterns) | ").append(metaMethods.size()).append(" | ").append(metaMethods.size()).append(" | 0 | 0 | 0 |\n");
        total += metaMethods.size();
        tj += metaMethods.size();
        sb.append("| **Total** | **").append(total).append("** | **").append(tj).append("** | **").append(tf).append("** | **").append(ts).append("** | **").append(tt).append("** |\n");
        System.out.print(sb);
    }
}
