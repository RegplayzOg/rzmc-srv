import java.io.BufferedOutputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.classfile.ClassBuilder;
import java.lang.classfile.ClassElement;
import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassHierarchyResolver;
import java.lang.classfile.ClassTransform;
import java.lang.classfile.CodeBuilder;
import java.lang.classfile.CodeElement;
import java.lang.classfile.CodeModel;
import java.lang.classfile.CodeTransform;
import java.lang.classfile.FieldModel;
import java.lang.classfile.Label;
import java.lang.classfile.MethodModel;
import java.lang.classfile.TypeKind;
import java.lang.constant.ClassDesc;
import java.lang.constant.ConstantDescs;
import java.lang.constant.MethodTypeDesc;
import java.lang.reflect.AccessFlag;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Enumeration;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.Consumer;
import java.util.jar.Attributes;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.jar.JarOutputStream;
import java.util.jar.Manifest;

public final class NmsPatcher {
    static final String ENTITY = "net/minecraft/world/entity/Entity";
    static final String LIVING = "net/minecraft/world/entity/LivingEntity";
    static final String AVATAR = "net/minecraft/world/entity/Avatar";
    static final String PLAYER = "net/minecraft/world/entity/player/Player";
    static final String SERVER_PLAYER = "net/minecraft/server/level/ServerPlayer";
    static final String LEVEL = "net/minecraft/world/level/Level";
    static final String SERVER_LEVEL = "net/minecraft/server/level/ServerLevel";
    static final String SERVER = "net/minecraft/server/MinecraftServer";
    static final String CONNECTION = "net/minecraft/network/Connection";
    static final String UTIL = "net/minecraft/util/Util";
    static final String BOOTSTRAP = "net/minecraft/server/Bootstrap";
    static final String PROFILER = "net/minecraft/util/profiling/jfr/JvmProfiler";
    static final String MIRROR = "dev/rzmc/bridge/nms/MirrorBridge";
    static final String NET = "dev/rzmc/bridge/net/RzmcNet";
    static final String FLAG = "rzmcMirror";

    static final Map<String, ClassPatch> PATCHES = new LinkedHashMap<>();
    static final Set<String> APPLIED = new LinkedHashSet<>();

    static final class ClassPatch {
        final Map<String, Consumer<MethodContext>> required = new LinkedHashMap<>();
        final Map<String, Consumer<MethodContext>> optional = new LinkedHashMap<>();
        final List<Consumer<ClassBuilder>> additions = new ArrayList<>();
        final List<String> added = new ArrayList<>();
        final List<String> widened = new ArrayList<>();
    }

    record MethodContext(MethodModel method, java.lang.classfile.MethodBuilder builder, CodeModel code) {
        void prefix(Consumer<CodeBuilder> head) {
            builder.transformCode(code, new CodeTransform() {
                @Override
                public void atStart(CodeBuilder b) {
                    head.accept(b);
                }

                @Override
                public void accept(CodeBuilder b, CodeElement e) {
                    b.with(e);
                }
            });
        }

        void replace(Consumer<CodeBuilder> body) {
            builder.withCode(body);
        }
    }

    static ClassDesc cls(String internal) {
        return ClassDesc.ofInternalName(internal);
    }

    static ClassPatch patch(String owner) {
        return PATCHES.computeIfAbsent(owner, k -> new ClassPatch());
    }

    static void widenField(String owner, String name) {
        patch(owner).widened.add(name);
    }

    static void guardMirror(MethodContext m, String bridgeName, String paramOwner) {
        MethodTypeDesc type = m.method().methodTypeSymbol();
        ClassDesc ret = type.returnType();
        m.prefix(b -> {
            Label original = b.newLabel();
            b.aload(0).getfield(cls(ENTITY), FLAG, ConstantDescs.CD_boolean).ifeq(original);
            b.aload(0).invokestatic(cls(MIRROR), bridgeName, MethodTypeDesc.of(ret, cls(paramOwner)));
            b.return_(TypeKind.from(ret));
            b.labelBinding(original);
        });
    }

    static void guardNet(MethodContext m, String hook, MethodTypeDesc hookType) {
        m.prefix(b -> {
            Label original = b.newLabel();
            b.aload(0);
            MethodTypeDesc type = m.method().methodTypeSymbol();
            int slot = 1;
            for (ClassDesc p : type.parameterList()) {
                TypeKind kind = TypeKind.from(p);
                b.loadLocal(kind, slot);
                slot += kind.slotSize();
            }
            b.invokestatic(cls(NET), hook, hookType);
            b.ifeq(original);
            b.return_();
            b.labelBinding(original);
        });
    }

    static void addMethod(String owner, String name, String desc, int flags, Consumer<CodeBuilder> body) {
        ClassPatch p = patch(owner);
        p.added.add(name + desc);
        p.additions.add(cb -> cb.withMethodBody(name, MethodTypeDesc.ofDescriptor(desc), flags, body));
    }

    static void addField(String owner, String name, ClassDesc type, int flags) {
        ClassPatch p = patch(owner);
        p.added.add(name + ":" + type.descriptorString());
        p.additions.add(cb -> cb.withField(name, type, flags));
    }

    static void bukkitGetter(String owner, String craft, String bridgeName) {
        String desc = "()L" + craft + ";";
        addMethod(owner, "getBukkitEntity", desc, ClassFile.ACC_PUBLIC, b -> {
            b.aload(0).invokestatic(cls(MIRROR), bridgeName, MethodTypeDesc.of(cls(craft), cls(owner)));
            b.areturn();
        });
    }

    static void mirrors() {
        String vec = "Lnet/minecraft/world/phys/Vec3;";
        Map<String, String> entity = new LinkedHashMap<>();
        entity.put("position()" + vec, "position");
        entity.put("getX()D", "getX");
        entity.put("getY()D", "getY");
        entity.put("getZ()D", "getZ");
        entity.put("blockPosition()Lnet/minecraft/core/BlockPos;", "blockPosition");
        entity.put("chunkPosition()Lnet/minecraft/world/level/ChunkPos;", "chunkPosition");
        entity.put("getYRot()F", "getYRot");
        entity.put("getXRot()F", "getXRot");
        entity.put("getYHeadRot()F", "getYHeadRot");
        entity.put("level()L" + LEVEL + ";", "level");
        entity.put("onGround()Z", "onGround");
        entity.put("getDeltaMovement()" + vec, "getDeltaMovement");
        entity.put("getBoundingBox()Lnet/minecraft/world/phys/AABB;", "getBoundingBox");
        entity.put("isShiftKeyDown()Z", "isShiftKeyDown");
        entity.put("isSprinting()Z", "isSprinting");
        entity.put("getPose()Lnet/minecraft/world/entity/Pose;", "getPose");
        entity.forEach((key, name) -> patch(ENTITY).required.put(key, m -> guardMirror(m, name, ENTITY)));
        for (String sub : List.of(LIVING, AVATAR, PLAYER, SERVER_PLAYER)) {
            entity.forEach((key, name) -> patch(sub).optional.put(key, m -> guardMirror(m, name, ENTITY)));
        }
        patch(LIVING).required.put("getYHeadRot()F", m -> guardMirror(m, "getYHeadRot", ENTITY));
        patch(LIVING).required.put("getHealth()F", m -> guardMirror(m, "getHealth", LIVING));
        patch(SERVER_PLAYER).required.put("level()L" + SERVER_LEVEL + ";", m -> guardMirror(m, "serverLevel", SERVER_PLAYER));
        addField(ENTITY, FLAG, ConstantDescs.CD_boolean, ClassFile.ACC_PUBLIC | ClassFile.ACC_TRANSIENT);
    }

    static void facade() {
        bukkitGetter(ENTITY, "org/bukkit/craftbukkit/entity/CraftEntity", "bukkitEntity");
        bukkitGetter(LIVING, "org/bukkit/craftbukkit/entity/CraftLivingEntity", "bukkitLiving");
        bukkitGetter(PLAYER, "org/bukkit/craftbukkit/entity/CraftHumanEntity", "bukkitHuman");
        bukkitGetter(SERVER_PLAYER, "org/bukkit/craftbukkit/entity/CraftPlayer", "bukkitPlayer");
        String world = "org/bukkit/craftbukkit/CraftWorld";
        addMethod(LEVEL, "getWorld", "()L" + world + ";", ClassFile.ACC_PUBLIC, b -> {
            b.aload(0).invokestatic(cls(MIRROR), "world", MethodTypeDesc.of(cls(world), cls(LEVEL)));
            b.areturn();
        });
        widenField("net/minecraft/server/network/ServerCommonPacketListenerImpl", "connection");
        widenField(CONNECTION, "channel");
        addMethod("net/minecraft/network/syncher/SynchedEntityData", "markDirty", "(Lnet/minecraft/network/syncher/EntityDataAccessor;)V", ClassFile.ACC_PUBLIC, CodeBuilder::return_);
        addField(SERVER, "server", cls("org/bukkit/craftbukkit/CraftServer"), ClassFile.ACC_PUBLIC);
        addMethod(SERVER, "getServer", "()L" + SERVER + ";", ClassFile.ACC_PUBLIC | ClassFile.ACC_STATIC, b -> {
            b.invokestatic(cls(MIRROR), "server", MethodTypeDesc.of(cls(SERVER)));
            b.areturn();
        });
        patch(SERVER).required.put("isRunning()Z", m -> m.replace(b -> {
            b.aload(0).invokestatic(cls(MIRROR), "serverRunning", MethodTypeDesc.of(ConstantDescs.CD_boolean, cls(SERVER)));
            b.ireturn();
        }));
        patch(SERVER_LEVEL).required.put("getNextEntityId()I", m -> m.replace(b -> {
            b.invokestatic(cls(MIRROR), "nextEntityId", MethodTypeDesc.of(ConstantDescs.CD_int));
            b.ireturn();
        }));
    }

    static void network() {
        ClassDesc connection = cls(CONNECTION);
        ClassDesc packet = cls("net/minecraft/network/protocol/Packet");
        ClassDesc context = cls("io/netty/channel/ChannelHandlerContext");
        ClassDesc listener = cls("io/netty/channel/ChannelFutureListener");
        ClassDesc protocol = cls("net/minecraft/network/ProtocolInfo");
        ClassDesc packetListener = cls("net/minecraft/network/PacketListener");
        ClassDesc bool = ConstantDescs.CD_boolean;
        ClassPatch p = patch(CONNECTION);
        p.required.put("channelRead0(" + context.descriptorString() + packet.descriptorString() + ")V",
                m -> guardNet(m, "channelRead", MethodTypeDesc.of(bool, connection, context, packet)));
        p.required.put("send(" + packet.descriptorString() + listener.descriptorString() + "Z)V",
                m -> guardNet(m, "send", MethodTypeDesc.of(bool, connection, packet, listener, bool)));
        p.required.put("setupInboundProtocol(" + protocol.descriptorString() + packetListener.descriptorString() + ")V",
                m -> guardNet(m, "inboundProtocol", MethodTypeDesc.of(bool, connection, protocol, packetListener)));
        p.required.put("setupOutboundProtocol(" + protocol.descriptorString() + ")V",
                m -> guardNet(m, "outboundProtocol", MethodTypeDesc.of(bool, connection, protocol)));
    }

    static void neutralize() {
        ClassDesc executor = cls("net/minecraft/TracingExecutor");
        Consumer<MethodContext> direct = m -> m.replace(b -> {
            b.aload(0).invokestatic(cls(MIRROR), "executor", MethodTypeDesc.of(executor, ConstantDescs.CD_String));
            b.areturn();
        });
        patch(UTIL).required.put("makeExecutor(Ljava/lang/String;)" + executor.descriptorString(), direct);
        patch(UTIL).required.put("makeIoExecutor(Ljava/lang/String;Z)" + executor.descriptorString(), direct);
        patch(BOOTSTRAP).required.put("wrapStreams()V", m -> m.replace(CodeBuilder::return_));
        patch(PROFILER).required.put("<clinit>()V", m -> m.replace(b -> {
            ClassDesc noop = cls(PROFILER + "$NoOpProfiler");
            b.new_(noop).dup().invokespecial(noop, "<init>", ConstantDescs.MTD_void);
            b.putstatic(cls(PROFILER), "INSTANCE", cls(PROFILER));
            b.return_();
        }));
    }

    static byte[] transform(ClassFile cf, String owner, byte[] bytes) {
        ClassPatch p = PATCHES.get(owner);
        ClassTransform t = new ClassTransform() {
            @Override
            public void accept(ClassBuilder cb, ClassElement element) {
                if (element instanceof MethodModel method) {
                    String key = method.methodName().stringValue() + method.methodType().stringValue();
                    Consumer<MethodContext> action = p.required.getOrDefault(key, p.optional.get(key));
                    if (action != null && !method.flags().has(AccessFlag.BRIDGE) && method.code().isPresent()) {
                        APPLIED.add(owner + " " + key);
                        cb.transformMethod(method, (mb, me) -> {
                            if (me instanceof CodeModel code) {
                                action.accept(new MethodContext(method, mb, code));
                            } else {
                                mb.with(me);
                            }
                        });
                        return;
                    }
                    if (p.added.contains(key)) {
                        throw new IllegalStateException("vanilla already declares " + owner + "." + key);
                    }
                }
                if (element instanceof FieldModel field && p.widened.contains(field.fieldName().stringValue())) {
                    APPLIED.add(owner + " " + field.fieldName().stringValue());
                    cb.withField(field.fieldName().stringValue(), field.fieldTypeSymbol(), f -> {
                        for (var part : field) {
                            if (part instanceof java.lang.classfile.AccessFlags flags) {
                                f.withFlags(flags.flagsMask() & ~(ClassFile.ACC_PRIVATE | ClassFile.ACC_PROTECTED) | ClassFile.ACC_PUBLIC);
                            } else {
                                f.with(part);
                            }
                        }
                    });
                    return;
                }
                cb.with(element);
            }

            @Override
            public void atEnd(ClassBuilder cb) {
                p.additions.forEach(a -> a.accept(cb));
                p.added.forEach(a -> APPLIED.add(owner + " " + a));
            }
        };
        return cf.transformClass(cf.parse(bytes), t);
    }

    static Manifest cleanManifest() {
        Manifest manifest = new Manifest();
        manifest.getMainAttributes().put(Attributes.Name.MANIFEST_VERSION, "1.0");
        return manifest;
    }

    static boolean dropped(String name) {
        if (name.equals("META-INF/MANIFEST.MF") || name.equals("log4j2.xml")) {
            return true;
        }
        return name.startsWith("META-INF/") && (name.endsWith(".SF") || name.endsWith(".RSA") || name.endsWith(".DSA") || name.endsWith(".EC"));
    }

    public static void main(String[] args) throws IOException {
        if (args.length < 2) {
            System.err.println("usage: NmsPatcher <server.jar> <patched.jar> [library classpath]");
            System.exit(2);
        }
        Path in = Path.of(args[0]);
        Path out = Path.of(args[1]);
        mirrors();
        facade();
        network();
        neutralize();
        List<URL> urls = new ArrayList<>();
        urls.add(in.toUri().toURL());
        if (args.length > 2) {
            for (String entry : args[2].split(File.pathSeparator)) {
                if (!entry.isEmpty()) {
                    urls.add(Path.of(entry).toUri().toURL());
                }
            }
        }
        Path tmp = out.resolveSibling(out.getFileName() + ".part");
        Files.createDirectories(out.toAbsolutePath().getParent());
        try (URLClassLoader loader = new URLClassLoader(urls.toArray(new URL[0]), ClassLoader.getPlatformClassLoader());
             JarFile jar = new JarFile(in.toFile(), false);
             OutputStream file = new BufferedOutputStream(Files.newOutputStream(tmp));
             JarOutputStream result = new JarOutputStream(file)) {
            ClassFile cf = ClassFile.of(ClassFile.ClassHierarchyResolverOption.of(ClassHierarchyResolver.ofResourceParsing(loader)));
            ByteArrayOutputStream manifest = new ByteArrayOutputStream();
            cleanManifest().write(manifest);
            write(result, "META-INF/MANIFEST.MF", manifest.toByteArray());
            Set<String> seen = new LinkedHashSet<>();
            for (Enumeration<JarEntry> e = jar.entries(); e.hasMoreElements(); ) {
                JarEntry entry = e.nextElement();
                String name = entry.getName();
                if (entry.isDirectory() || dropped(name)) {
                    continue;
                }
                byte[] bytes;
                try (InputStream stream = jar.getInputStream(entry)) {
                    bytes = stream.readAllBytes();
                }
                if (name.endsWith(".class")) {
                    String owner = name.substring(0, name.length() - 6);
                    if (PATCHES.containsKey(owner)) {
                        seen.add(owner);
                        bytes = transform(cf, owner, bytes);
                    }
                }
                write(result, name, bytes);
            }
            List<String> missing = new ArrayList<>();
            PATCHES.forEach((owner, p) -> {
                if (!seen.contains(owner)) {
                    missing.add(owner);
                } else {
                    p.required.keySet().forEach(key -> {
                        if (!APPLIED.contains(owner + " " + key)) {
                            missing.add(owner + " " + key);
                        }
                    });
                }
            });
            if (!missing.isEmpty()) {
                throw new IllegalStateException("patch targets not found: " + missing);
            }
            List<String> report = new ArrayList<>(APPLIED);
            Collections.sort(report);
            write(result, "META-INF/rzmc-patches.txt", String.join("\n", report).getBytes(StandardCharsets.UTF_8));
        } catch (Throwable t) {
            Files.deleteIfExists(tmp);
            throw t;
        }
        Files.move(tmp, out, StandardCopyOption.REPLACE_EXISTING);
        System.out.println("patched " + APPLIED.size() + " members into " + out);
    }

    static void write(JarOutputStream out, String name, byte[] bytes) throws IOException {
        JarEntry entry = new JarEntry(name);
        entry.setTime(315532800000L);
        out.putNextEntry(entry);
        out.write(bytes);
        out.closeEntry();
    }
}
