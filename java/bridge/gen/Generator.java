import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.Type;
import java.lang.reflect.TypeVariable;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.StringJoiner;
import java.util.stream.Collectors;

public final class Generator {
    static final java.util.Set<String> SOFT = java.util.Set.of("ItemMeta", "ItemStack", "Scoreboard", "Objective", "Team", "KeyedBossBar", "AttributeInstance", "Score", "PlayerProfile", "ItemFactory", "HelpMap", "ScoreboardManager", "Registry");

    static boolean nms() {
        try {
            Class.forName("net.minecraft.world.entity.Entity", false, Generator.class.getClassLoader());
            return true;
        } catch (ClassNotFoundException e) {
            return false;
        }
    }

    static String ownerKind(String simple) {
        return switch (simple) {
            case "Server" -> "server";
            case "World" -> "world";
            case "Player", "LivingEntity", "Entity" -> "entity";
            case "Block", "BlockState" -> "block";
            case "Chunk" -> "chunk";
            case "Inventory", "PlayerInventory" -> "inventory";
            case "OfflinePlayer" -> "offline";
            default -> null;
        };
    }

    static String tn(Type t) {
        return t.getTypeName().replace('$', '.');
    }

    static void bind(Type t, Map<TypeVariable<?>, Type> out) {
        if (t instanceof java.lang.reflect.ParameterizedType pt && pt.getRawType() instanceof Class<?> raw) {
            TypeVariable<?>[] vars = raw.getTypeParameters();
            for (int i = 0; i < vars.length; i++) {
                out.put(vars[i], pt.getActualTypeArguments()[i]);
            }
            supertypes(raw, out);
        } else if (t instanceof Class<?> c) {
            supertypes(c, out);
        }
    }

    static void supertypes(Class<?> c, Map<TypeVariable<?>, Type> out) {
        bind(c.getGenericSuperclass(), out);
        for (Type t : c.getGenericInterfaces()) {
            bind(t, out);
        }
    }

    static String resolved(Type t, Map<TypeVariable<?>, Type> bound) {
        if (t instanceof TypeVariable<?> v && bound.containsKey(v)) {
            return resolved(bound.get(v), bound);
        }
        if (t instanceof java.lang.reflect.ParameterizedType pt && pt.getRawType() instanceof Class<?> raw) {
            return raw.getCanonicalName() + "<" + Arrays.stream(pt.getActualTypeArguments()).map(a -> resolved(a, bound)).collect(Collectors.joining(", ")) + ">";
        }
        return tn(t);
    }

    static String tparams(TypeVariable<?>[] tps) {
        if (tps.length == 0) {
            return "";
        }
        StringJoiner j = new StringJoiner(", ", "<", "> ");
        for (TypeVariable<?> tv : tps) {
            StringJoiner b = new StringJoiner(" & ");
            for (Type bound : tv.getBounds()) {
                if (bound != Object.class) {
                    b.add(tn(bound));
                }
            }
            j.add(tv.getName() + (b.length() > 0 ? " extends " + b : ""));
        }
        return j.toString();
    }

    static String throwsClause(Method m) {
        Class<?>[] ex = m.getExceptionTypes();
        if (ex.length == 0) {
            return "";
        }
        return " throws " + Arrays.stream(ex).map(Class::getCanonicalName).collect(Collectors.joining(", "));
    }

    public static void main(String[] args) throws Exception {
        Path targets = Path.of(args[0]);
        Path out = Path.of(args[1]);
        Files.createDirectories(out);
        List<String> names = new ArrayList<>();
        for (String line : Files.readAllLines(targets)) {
            line = line.trim();
            if (!line.isEmpty()) {
                names.add(line);
            }
        }
        StringBuilder index = new StringBuilder();
        StringBuilder forwarded = new StringBuilder();
        for (String name : names) {
            String[] parts = name.split("[+]");
            Class<?> iface = Class.forName(parts[0], false, Generator.class.getClassLoader());
            List<Class<?>> extras = new ArrayList<>();
            for (int pi = 1; pi < parts.length; pi++) {
                extras.add(Class.forName(parts[pi], false, Generator.class.getClassLoader()));
            }
            String simple = iface.getSimpleName();
            Map<String, Method> chosen = new LinkedHashMap<>();
            List<Method> all = new ArrayList<>(Arrays.asList(iface.getMethods()));
            for (Class<?> x : extras) {
                all.addAll(Arrays.asList(x.getMethods()));
            }
            for (Method m : all) {
                boolean wanted = iface.isInterface() ? Modifier.isAbstract(m.getModifiers()) : !Modifier.isFinal(m.getModifiers()) && m.getDeclaringClass() == iface;
                if (!wanted || Modifier.isStatic(m.getModifiers()) || iface.isInterface() && m.getName().equals("clone")) {
                    continue;
                }
                String key = m.getName() + Arrays.toString(m.getParameterTypes());
                Method prev = chosen.get(key);
                if (prev == null || prev.getReturnType().isAssignableFrom(m.getReturnType()) && prev.getReturnType() != m.getReturnType()) {
                    chosen.put(key, m);
                }
            }
            TypeVariable<?>[] ctp = iface.getTypeParameters();
            String use = ctp.length == 0 ? "" : "<" + Arrays.stream(ctp).map(TypeVariable::getName).collect(Collectors.joining(", ")) + ">";
            StringBuilder sb = new StringBuilder();
            sb.append("package dev.rzmc.bridge.gen;\n\n");
            sb.append("@SuppressWarnings({\"unchecked\", \"rawtypes\", \"deprecation\", \"removal\"})\n");
            sb.append("public abstract class Gen").append(simple).append(tparams(ctp).trim()).append(iface.getName().equals("org.bukkit.entity.Player") && nms() ? " extends org.bukkit.craftbukkit.entity.CraftLivingEntity" : "").append(iface.isInterface() ? " implements " : " extends ").append(iface.getCanonicalName()).append(use);
            for (Class<?> x : extras) {
                sb.append(", ").append(x.getCanonicalName());
            }
            sb.append(" {\n");
            int count = 0;
            for (Method m : chosen.values()) {
                StringJoiner params = new StringJoiner(", ");
                StringJoiner shown = new StringJoiner(",");
                Class<?>[] pts = m.getParameterTypes();
                Type[] gts = m.getGenericParameterTypes();
                for (int i = 0; i < pts.length; i++) {
                    params.add(tn(gts[i]) + " a" + i);
                    shown.add(pts[i].getSimpleName());
                }
                sb.append("    @Override\n    public ").append(tparams(m.getTypeParameters())).append(tn(m.getGenericReturnType())).append(' ').append(m.getName()).append('(').append(params).append(")").append(throwsClause(m)).append(" {\n");
                String kind = ownerKind(simple);
                String sigText = simple + "#" + m.getName() + "(" + shown + ")";
                if (kind != null) {
                    forwarded.append(kind).append(".call").append((char) 9).append(sigText).append((char) 10);
                }
                Class<?> rt = m.getReturnType();
                String rtName = rt.isArray() ? rt.getComponentType().getCanonicalName() + "[]" : rt.getCanonicalName();
                if (kind == null && !SOFT.contains(simple)) {
                    sb.append("        dev.rzmc.bridge.Missing.hit(\"").append(sigText).append("\");\n");
                    sb.append("        throw new UnsupportedOperationException(\"Rzmc does not implement ").append(sigText).append(" yet\");\n    }\n");
                } else {
                    String elem = "null";
                    if (m.getGenericReturnType() instanceof java.lang.reflect.ParameterizedType pt && pt.getActualTypeArguments().length == 1) {
                        Type ta = pt.getActualTypeArguments()[0];
                        Class<?> ec = ta instanceof Class<?> c ? c : ta instanceof java.lang.reflect.ParameterizedType p2 && p2.getRawType() instanceof Class<?> c2 ? c2 : ta instanceof java.lang.reflect.WildcardType w && w.getUpperBounds()[0] instanceof Class<?> c3 ? c3 : null;
                        if (ec != null) {
                            elem = ec.getCanonicalName() + ".class";
                        }
                    }
                    StringJoiner argNames = new StringJoiner(", ");
                    for (int i = 0; i < pts.length; i++) {
                        argNames.add("a" + i);
                    }
                    String call = kind == null
                        ? "dev.rzmc.bridge.Props.soft(\"" + sigText + "\", " + rtName + ".class)"
                        : "dev.rzmc.bridge.Props.forward(rzmcOwner(), \"" + m.getName() + "\", \"" + sigText + "\", new Object[] {" + argNames + "}, " + rtName + ".class, " + elem + ")";
                    if (rt == void.class) {
                        sb.append("        ").append(call).append(";\n    }\n");
                    } else if (rt.isPrimitive()) {
                        String fn = switch (rt.getName()) {
                            case "boolean" -> "asBool";
                            case "int" -> "asInt";
                            case "long" -> "asLong";
                            case "double" -> "asDouble";
                            case "float" -> "asFloat";
                            case "short" -> "asShort";
                            case "byte" -> "asByte";
                            default -> "asChar";
                        };
                        sb.append("        return dev.rzmc.bridge.Bag.").append(fn).append('(').append(call).append(");\n    }\n");
                    } else {
                        sb.append("        return (").append(tn(m.getGenericReturnType())).append(") ").append(call).append(";\n    }\n");
                    }
                }
                count++;
            }
            if (ownerKind(simple) != null) {
                sb.append("    protected abstract String rzmcOwner();\n");
            }
            if (iface.isInterface() && !simple.equals("ItemMeta")) {
                for (Method cm : iface.getMethods()) {
                    if (cm.getName().equals("clone") && cm.getParameterCount() == 0 && Modifier.isAbstract(cm.getModifiers())) {
                        sb.append("    @Override\n    public abstract ").append(tn(cm.getGenericReturnType())).append(" clone();\n");
                        break;
                    }
                }
            }
            if (simple.equals("ItemMeta")) {
                sb.append("    @Override\n    public abstract dev.rzmc.bridge.RzmcItemMeta clone();\n");
            }
            sb.append("}\n");
            Files.writeString(out.resolve("Gen" + simple + ".java"), sb.toString());
            index.append(name).append(' ').append(count).append(' ').append(ownerKind(simple) != null ? "forward" : SOFT.contains(simple) ? "soft" : "throw").append('\n');
        }
        Files.writeString(out.resolve("index.txt"), index.toString());
        Files.writeString(out.resolve("forwarded.tsv"), forwarded.toString());
        if (args.length > 3) {
            metas(Path.of(args[2]), Path.of(args[3]));
        }
        if (args.length > 5) {
            regs(Path.of(args[4]), Path.of(args[5]));
        }
    }

    static void regs(Path list, Path outDir) throws Exception {
        Files.createDirectories(outDir);
        ClassLoader cl = Generator.class.getClassLoader();
        for (String line : Files.readAllLines(list)) {
            line = line.trim();
            if (line.isEmpty()) {
                continue;
            }
            Class<?> cls = Class.forName(line, false, cl);
            String simple = cls.getSimpleName();
            Map<String, Method> chosen = new LinkedHashMap<>();
            for (Method m : cls.getMethods()) {
                if (!Modifier.isAbstract(m.getModifiers()) || Modifier.isStatic(m.getModifiers()) || m.getName().equals("getKey")) {
                    continue;
                }
                String key = m.getName() + Arrays.toString(m.getParameterTypes());
                Method prev = chosen.get(key);
                if (prev == null || prev.getReturnType().isAssignableFrom(m.getReturnType()) && prev.getReturnType() != m.getReturnType()) {
                    chosen.put(key, m);
                }
            }
            Map<TypeVariable<?>, Type> bound = new java.util.HashMap<>();
            supertypes(cls, bound);
            StringBuilder sb = new StringBuilder();
            sb.append("package dev.rzmc.bridge.reg;\n\n@SuppressWarnings({\"unchecked\", \"rawtypes\", \"deprecation\", \"removal\"})\n");
            String clsTp = cls.getTypeParameters().length == 0 ? "" : tparams(cls.getTypeParameters()).trim();
            String clsArgs = cls.getTypeParameters().length == 0 ? "" : "<" + String.join(", ", Arrays.stream(cls.getTypeParameters()).map(TypeVariable::getName).toArray(String[]::new)) + ">";
            sb.append("public final class Reg").append(simple).append(clsTp).append(" extends ").append(cls.getCanonicalName()).append(clsArgs).append(" {\n");
            sb.append("    private final org.bukkit.NamespacedKey key;\n\n");
            sb.append("    public Reg").append(simple).append("(org.bukkit.NamespacedKey key) {\n        this.key = key;\n    }\n\n");
            sb.append("    @Override\n    public org.bukkit.NamespacedKey getKey() {\n        return key;\n    }\n\n");
            sb.append("    @Override\n    public int hashCode() {\n        return key.hashCode();\n    }\n\n");
            sb.append("    @Override\n    public boolean equals(Object o) {\n        return o instanceof org.bukkit.Keyed k && k.getKey().equals(key);\n    }\n\n");
            sb.append("    @Override\n    public String toString() {\n        return \"").append(simple).append("{\" + key + \"}\";\n    }\n");
            for (Method m : chosen.values()) {
                StringJoiner params = new StringJoiner(", ");
                StringJoiner names = new StringJoiner(", ");
                Type[] gts = m.getGenericParameterTypes();
                for (int i = 0; i < gts.length; i++) {
                    params.add(resolved(gts[i], bound) + " a" + i);
                    names.add("a" + i);
                }
                Class<?> rt = m.getReturnType();
                String rtName = rt.isArray() ? rt.getComponentType().getCanonicalName() + "[]" : rt.getCanonicalName();
                String elem = "null";
                if (m.getGenericReturnType() instanceof java.lang.reflect.ParameterizedType pt && pt.getActualTypeArguments().length == 1 && pt.getActualTypeArguments()[0] instanceof Class<?> ec) {
                    elem = ec.getCanonicalName() + ".class";
                }
                sb.append("\n    @Override\n    public ").append(tparams(m.getTypeParameters())).append(resolved(m.getGenericReturnType(), bound)).append(' ').append(m.getName()).append('(').append(params).append(")").append(throwsClause(m)).append(" {\n");
                String call = "dev.rzmc.bridge.RegData.call(\"" + simple + "\", key, \"" + m.getName() + "\", new Object[] {" + names + "}, " + rtName + ".class, " + elem + ")";
                if (rt == void.class) {
                    sb.append("        ").append(call).append(";\n");
                } else if (rt.isPrimitive()) {
                    String fn = switch (rt.getName()) {
                        case "boolean" -> "asBool";
                        case "int" -> "asInt";
                        case "long" -> "asLong";
                        case "double" -> "asDouble";
                        case "float" -> "asFloat";
                        case "short" -> "asShort";
                        case "byte" -> "asByte";
                        default -> "asChar";
                    };
                    sb.append("        return dev.rzmc.bridge.Bag.").append(fn).append('(').append(call).append(");\n");
                } else {
                    sb.append("        return (").append(resolved(m.getGenericReturnType(), bound)).append(") ").append(call).append(";\n");
                }
                sb.append("    }\n");
            }
            sb.append("}\n");
            Files.writeString(outDir.resolve("Reg" + simple + ".java"), sb.toString());
        }
    }

    static void metas(Path list, Path metaOut) throws Exception {
        Files.createDirectories(metaOut);
        ClassLoader cl = Generator.class.getClassLoader();
        java.util.Set<String> inherited = new java.util.HashSet<>();
        for (String bn : new String[] {"org.bukkit.inventory.meta.ItemMeta", "org.bukkit.inventory.meta.Damageable", "org.bukkit.inventory.meta.Repairable"}) {
            for (Method m : Class.forName(bn, false, cl).getMethods()) {
                inherited.add(m.getName() + Arrays.toString(m.getParameterTypes()));
            }
        }
        for (String line : Files.readAllLines(list)) {
            line = line.trim();
            if (line.isEmpty()) {
                continue;
            }
            Class<?> iface = Class.forName(line, false, cl);
            String simple = iface.getSimpleName();
            String canon = iface.getCanonicalName();
            Map<String, Method> chosen = new LinkedHashMap<>();
            for (Method m : iface.getMethods()) {
                String key = m.getName() + Arrays.toString(m.getParameterTypes());
                if (!Modifier.isAbstract(m.getModifiers()) || Modifier.isStatic(m.getModifiers()) || inherited.contains(key) || m.getName().equals("clone")) {
                    continue;
                }
                Method prev = chosen.get(key);
                if (prev == null || prev.getReturnType().isAssignableFrom(m.getReturnType()) && prev.getReturnType() != m.getReturnType()) {
                    chosen.put(key, m);
                }
            }
            StringBuilder sb = new StringBuilder();
            sb.append("package dev.rzmc.bridge.meta;\n\n@SuppressWarnings({\"unchecked\", \"rawtypes\", \"deprecation\", \"removal\"})\n");
            sb.append("@org.bukkit.configuration.serialization.SerializableAs(\"ItemMeta\")\n");
            sb.append("public final class Meta").append(simple).append(" extends dev.rzmc.bridge.RzmcItemMeta implements ").append(canon).append(" {\n");
            sb.append("    public Meta").append(simple).append("() {\n    }\n\n");
            sb.append("    public Meta").append(simple).append("(java.util.Map<String, Object> map) {\n        super(map);\n    }\n\n");
            sb.append("    @Override\n    public Meta").append(simple).append(" clone() {\n        return (Meta").append(simple).append(") super.clone();\n    }\n");
            for (Method m : chosen.values()) {
                StringJoiner params = new StringJoiner(", ");
                StringJoiner names = new StringJoiner(", ");
                Type[] gts = m.getGenericParameterTypes();
                for (int i = 0; i < gts.length; i++) {
                    params.add(tn(gts[i]) + " a" + i);
                    names.add("a" + i);
                }
                Class<?> rt = m.getReturnType();
                sb.append("\n    @Override\n    public ").append(tparams(m.getTypeParameters())).append(tn(m.getGenericReturnType())).append(' ').append(m.getName()).append('(').append(params).append(")").append(throwsClause(m)).append(" {\n");
                String rtName = rt.isArray() ? rt.getComponentType().getCanonicalName() + "[]" : rt.getCanonicalName();
                String call = "dev.rzmc.bridge.Bag.call(this, \"" + m.getName() + "\", new Object[] {" + names + "}, " + rtName + ".class)";
                if (rt == void.class) {
                    sb.append("        ").append(call).append(";\n");
                } else if (rt.isPrimitive()) {
                    String fn = switch (rt.getName()) {
                        case "boolean" -> "asBool";
                        case "int" -> "asInt";
                        case "long" -> "asLong";
                        case "double" -> "asDouble";
                        case "float" -> "asFloat";
                        case "short" -> "asShort";
                        case "byte" -> "asByte";
                        default -> "asChar";
                    };
                    sb.append("        return dev.rzmc.bridge.Bag.").append(fn).append('(').append(call).append(");\n");
                } else {
                    sb.append("        return (").append(tn(m.getGenericReturnType())).append(") ").append(call).append(";\n");
                }
                sb.append("    }\n");
            }
            sb.append("}\n");
            Files.writeString(metaOut.resolve("Meta" + simple + ".java"), sb.toString());
        }
    }
}
