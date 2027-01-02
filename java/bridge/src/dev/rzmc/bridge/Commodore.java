package dev.rzmc.bridge;

import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassModel;
import java.lang.classfile.CodeModel;
import java.lang.classfile.MethodModel;
import java.lang.classfile.Opcode;
import java.lang.classfile.instruction.FieldInstruction;
import java.lang.classfile.instruction.InvokeInstruction;
import java.lang.constant.ClassDesc;
import java.lang.constant.MethodTypeDesc;
import org.bukkit.Material;

public final class Commodore {
    private static final ClassDesc MATERIAL = ClassDesc.of("org.bukkit.Material");
    private static final java.util.Set<String> SPIGOT_CONFIGS = java.util.Set.of("getConfig", "getBukkitConfig", "getSpigotConfig", "getPaperConfig");
    private static final ClassDesc ROUTES = ClassDesc.of("dev.rzmc.bridge.LegacyRoutes");
    private static final ClassDesc STRING = ClassDesc.of("java.lang.String");

    private Commodore() {
    }

    private static boolean modern(String name) {
        try {
            return !Material.valueOf(name).name().startsWith("LEGACY_");
        } catch (IllegalArgumentException e) {
            return false;
        }
    }

    private static boolean exists(String name) {
        try {
            Material.valueOf(name);
            return true;
        } catch (IllegalArgumentException e) {
            return false;
        }
    }

    private static final java.util.Map<String, java.util.Map<String, String>> RENAMES = new java.util.HashMap<>();
    private static final byte[][] MARKERS = {
        "org/bukkit/enchantments/Enchantment".getBytes(java.nio.charset.StandardCharsets.ISO_8859_1),
        "org/bukkit/potion/PotionEffectType".getBytes(java.nio.charset.StandardCharsets.ISO_8859_1),
        "org/bukkit/attribute/Attribute".getBytes(java.nio.charset.StandardCharsets.ISO_8859_1),
        "org/bukkit/Server$Spigot".getBytes(java.nio.charset.StandardCharsets.ISO_8859_1),
    };

    static {
        java.util.Map<String, String> ench = new java.util.HashMap<>();
        String[] e = {
            "DAMAGE_ALL=SHARPNESS", "DAMAGE_UNDEAD=SMITE", "DAMAGE_ARTHROPODS=BANE_OF_ARTHROPODS", "PROTECTION_ENVIRONMENTAL=PROTECTION", "PROTECTION_FIRE=FIRE_PROTECTION",
            "PROTECTION_FALL=FEATHER_FALLING", "PROTECTION_EXPLOSIONS=BLAST_PROTECTION", "PROTECTION_PROJECTILE=PROJECTILE_PROTECTION", "OXYGEN=RESPIRATION", "WATER_WORKER=AQUA_AFFINITY",
            "ARROW_DAMAGE=POWER", "ARROW_KNOCKBACK=PUNCH", "ARROW_FIRE=FLAME", "ARROW_INFINITE=INFINITY", "DIG_SPEED=EFFICIENCY", "DURABILITY=UNBREAKING", "LOOT_BONUS_BLOCKS=FORTUNE",
            "LOOT_BONUS_MOBS=LOOTING", "LUCK=LUCK_OF_THE_SEA", "SWEEPING=SWEEPING_EDGE"
        };
        for (String p : e) {
            int i = p.indexOf('=');
            ench.put(p.substring(0, i), p.substring(i + 1));
        }
        RENAMES.put("org/bukkit/enchantments/Enchantment", ench);
        java.util.Map<String, String> eff = new java.util.HashMap<>();
        String[] f = {
            "SLOW=SLOWNESS", "FAST_DIGGING=HASTE", "SLOW_DIGGING=MINING_FATIGUE", "INCREASE_DAMAGE=STRENGTH", "HEAL=INSTANT_HEALTH", "HARM=INSTANT_DAMAGE", "JUMP=JUMP_BOOST",
            "CONFUSION=NAUSEA", "DAMAGE_RESISTANCE=RESISTANCE"
        };
        for (String p : f) {
            int i = p.indexOf('=');
            eff.put(p.substring(0, i), p.substring(i + 1));
        }
        RENAMES.put("org/bukkit/potion/PotionEffectType", eff);
        RENAMES.put("org/bukkit/attribute/Attribute", new java.util.HashMap<>());
    }

    public static boolean needsPass(byte[] bytes) {
        for (byte[] m : MARKERS) {
            if (contains(bytes, m)) {
                return true;
            }
        }
        return false;
    }

    private static boolean contains(byte[] hay, byte[] needle) {
        outer:
        for (int i = 0; i + needle.length <= hay.length; i++) {
            if (hay[i] != needle[0]) {
                continue;
            }
            for (int j = 1; j < needle.length; j++) {
                if (hay[i + j] != needle[j]) {
                    continue outer;
                }
            }
            return true;
        }
        return false;
    }

    private static String renamed(String owner, String name) {
        java.util.Map<String, String> table = RENAMES.get(owner);
        if (table == null) {
            return null;
        }
        try {
            Class<?> c = Class.forName(owner.replace('/', '.'));
            try {
                c.getField(name);
                return null;
            } catch (NoSuchFieldException ex) {
            }
            String target = table.get(name);
            if (target == null && owner.endsWith("/Attribute")) {
                for (String prefix : new String[] {"GENERIC_", "PLAYER_", "HORSE_", "ZOMBIE_"}) {
                    if (name.startsWith(prefix)) {
                        target = name.substring(prefix.length());
                    }
                }
                if (name.equals("GENERIC_ATTACK_SPEED") || name.equals("GENERIC_ATTACK_DAMAGE")) {
                    target = name.substring(8);
                }
            }
            if (target == null) {
                return null;
            }
            try {
                c.getField(target);
                return target;
            } catch (NoSuchFieldException ex) {
                return null;
            }
        } catch (ClassNotFoundException ex) {
            return null;
        }
    }

    public static byte[] rewrite(byte[] bytes) {
        return rewrite(bytes, true);
    }

    public static byte[] rewrite(byte[] bytes, boolean legacy) {
        ClassFile cf = ClassFile.of();
        ClassModel cm = cf.parse(bytes);
        return cf.transformClass(cm, (cb, ce) -> {
            if (ce instanceof MethodModel mm) {
                cb.transformMethod(mm, (mb, me) -> {
                    if (me instanceof CodeModel code) {
                        mb.transformCode(code, (cob, coe) -> {
                            if (coe instanceof FieldInstruction fr && fr.opcode() == Opcode.GETSTATIC && RENAMES.containsKey(fr.owner().asInternalName())) {
                                String target = renamed(fr.owner().asInternalName(), fr.name().stringValue());
                                if (target != null) {
                                    cob.getstatic(fr.owner().asSymbol(), target, fr.typeSymbol());
                                    return;
                                }
                            } else if (legacy && coe instanceof FieldInstruction fi && fi.opcode() == Opcode.GETSTATIC && fi.owner().asInternalName().equals("org/bukkit/Material")) {
                                String n = fi.name().stringValue();
                                if (!n.startsWith("LEGACY_") && !modern(n) && exists("LEGACY_" + n)) {
                                    cob.getstatic(MATERIAL, "LEGACY_" + n, MATERIAL);
                                    return;
                                }
                            } else if (coe instanceof InvokeInstruction si && si.opcode() == Opcode.INVOKEVIRTUAL && si.owner().asInternalName().equals("org/bukkit/Server$Spigot") && si.type().stringValue().equals("()Lorg/bukkit/configuration/file/YamlConfiguration;") && SPIGOT_CONFIGS.contains(si.name().stringValue())) {
                                cob.invokestatic(ROUTES, "spigot" + si.name().stringValue(), MethodTypeDesc.of(ClassDesc.of("org.bukkit.configuration.file.YamlConfiguration"), ClassDesc.ofInternalName("org/bukkit/Server$Spigot")));
                                return;
                            } else if (legacy && coe instanceof InvokeInstruction ii) {
                                String owner = ii.owner().asInternalName();
                                String name = ii.name().stringValue();
                                String desc = ii.type().stringValue();
                                if (owner.equals("org/bukkit/Material") && ii.opcode() == Opcode.INVOKESTATIC) {
                                    if (name.equals("valueOf") && desc.equals("(Ljava/lang/String;)Lorg/bukkit/Material;")) {
                                        cob.invokestatic(ROUTES, "valueOf", MethodTypeDesc.of(MATERIAL, STRING));
                                        return;
                                    }
                                    if (name.equals("getMaterial") && desc.equals("(Ljava/lang/String;)Lorg/bukkit/Material;")) {
                                        cob.invokestatic(ROUTES, "getMaterial", MethodTypeDesc.of(MATERIAL, STRING));
                                        return;
                                    }
                                    if (name.equals("matchMaterial") && desc.equals("(Ljava/lang/String;)Lorg/bukkit/Material;")) {
                                        cob.invokestatic(ROUTES, "matchMaterial", MethodTypeDesc.of(MATERIAL, STRING));
                                        return;
                                    }
                                } else if (name.equals("getType") && desc.equals("()Lorg/bukkit/Material;") && (owner.equals("org/bukkit/block/Block") || owner.equals("org/bukkit/block/BlockState") || owner.equals("org/bukkit/inventory/ItemStack"))) {
                                    cob.invokestatic(ROUTES, "getType", MethodTypeDesc.of(MATERIAL, ClassDesc.ofInternalName(owner)));
                                    return;
                                }
                            }
                            cob.with(coe);
                        });
                    } else {
                        mb.with(me);
                    }
                });
            } else {
                cb.with(ce);
            }
        });
    }
}
