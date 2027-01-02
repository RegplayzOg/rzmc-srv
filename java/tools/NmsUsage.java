import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassModel;
import java.lang.classfile.constantpool.ClassEntry;
import java.lang.classfile.constantpool.FieldRefEntry;
import java.lang.classfile.constantpool.MemberRefEntry;
import java.lang.classfile.constantpool.PoolEntry;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Enumeration;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.TreeSet;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.stream.Stream;

public final class NmsUsage {
    static final class Result {
        final Set<String> resolved = new TreeSet<>();
        final Set<String> patched = new TreeSet<>();
        final Set<String> missing = new TreeSet<>();
    }

    private final ClassLoader loader;
    private final Set<String> patches;
    private final Map<String, Optional<ClassModel>> classes = new HashMap<>();

    private NmsUsage(ClassLoader loader, Set<String> patches) {
        this.loader = loader;
        this.patches = patches;
    }

    static boolean internal(String owner) {
        return owner.startsWith("net/minecraft/") || owner.startsWith("org/bukkit/craftbukkit/");
    }

    private Optional<ClassModel> find(String name) {
        return classes.computeIfAbsent(name, n -> {
            try (InputStream in = loader.getResourceAsStream(n + ".class")) {
                return in == null ? Optional.empty() : Optional.of(ClassFile.of().parse(in.readAllBytes()));
            } catch (IOException e) {
                return Optional.empty();
            }
        });
    }

    private String declaring(String owner, String name, String descriptor, boolean field, Set<String> seen) {
        if (!seen.add(owner)) {
            return null;
        }
        Optional<ClassModel> found = find(owner);
        if (found.isEmpty()) {
            return null;
        }
        ClassModel model = found.get();
        boolean here = field
                ? model.fields().stream().anyMatch(f -> f.fieldName().equalsString(name) && f.fieldType().equalsString(descriptor))
                : model.methods().stream().anyMatch(m -> m.methodName().equalsString(name) && m.methodType().equalsString(descriptor));
        if (here) {
            return owner;
        }
        if (name.equals("<init>")) {
            return null;
        }
        List<ClassEntry> parents = new ArrayList<>(model.interfaces());
        model.superclass().ifPresent(parents::add);
        for (ClassEntry parent : parents) {
            String result = declaring(parent.asInternalName(), name, descriptor, field, seen);
            if (result != null) {
                return result;
            }
        }
        return null;
    }

    private void inspect(byte[] bytes, Result result) {
        for (PoolEntry entry : ClassFile.of().parse(bytes).constantPool()) {
            if (entry instanceof MemberRefEntry member) {
                String owner = member.owner().asInternalName();
                if (!internal(owner)) {
                    continue;
                }
                boolean field = entry instanceof FieldRefEntry;
                String name = member.name().stringValue();
                String descriptor = member.type().stringValue();
                String key = name + (field ? ":" : "") + descriptor;
                String label = (field ? "field " : "method ") + owner + "." + key;
                String home = declaring(owner, name, descriptor, field, new HashSet<>());
                if (home == null) {
                    result.missing.add(label);
                } else if (patches.contains(home + " " + key)) {
                    result.patched.add(label);
                } else {
                    result.resolved.add(label);
                }
            } else if (entry instanceof ClassEntry type) {
                String name = type.asInternalName();
                if (name.startsWith("[")) {
                    name = name.substring(name.lastIndexOf('[') + 1);
                    name = name.startsWith("L") ? name.substring(1, name.length() - 1) : "";
                }
                if (internal(name)) {
                    (find(name).isPresent() ? result.resolved : result.missing).add("class " + name);
                }
            }
        }
    }

    private Result scan(Path jar) throws IOException {
        Result result = new Result();
        try (JarFile file = new JarFile(jar.toFile(), false)) {
            for (Enumeration<JarEntry> e = file.entries(); e.hasMoreElements(); ) {
                JarEntry entry = e.nextElement();
                if (!entry.getName().endsWith(".class") || entry.getName().endsWith("module-info.class")) {
                    continue;
                }
                try (InputStream in = file.getInputStream(entry)) {
                    inspect(in.readAllBytes(), result);
                } catch (IllegalArgumentException bad) {
                    System.err.println("skipped " + jar.getFileName() + "!" + entry.getName() + ": " + bad.getMessage());
                }
            }
        }
        return result;
    }

    static Set<String> readPatches(Path patched) throws IOException {
        try (JarFile file = new JarFile(patched.toFile(), false)) {
            JarEntry entry = file.getJarEntry("META-INF/rzmc-patches.txt");
            if (entry == null) {
                throw new IOException(patched + " was not written by NmsPatcher");
            }
            try (InputStream in = file.getInputStream(entry)) {
                return new HashSet<>(new String(in.readAllBytes(), StandardCharsets.UTF_8).lines().toList());
            }
        }
    }

    public static void main(String[] args) throws IOException {
        Path patched = null;
        String classpath = "";
        boolean all = false;
        List<Path> plugins = new ArrayList<>();
        for (int i = 0; i < args.length; i++) {
            if (args[i].equals("--patched") && i + 1 < args.length) {
                patched = Path.of(args[++i]);
            } else if (args[i].equals("--classpath") && i + 1 < args.length) {
                classpath = args[++i];
            } else if (args[i].equals("--all")) {
                all = true;
            } else if (Files.isDirectory(Path.of(args[i]))) {
                try (Stream<Path> files = Files.list(Path.of(args[i]))) {
                    files.filter(p -> p.getFileName().toString().toLowerCase().endsWith(".jar")).sorted().forEach(plugins::add);
                }
            } else {
                plugins.add(Path.of(args[i]));
            }
        }
        if (patched == null || plugins.isEmpty()) {
            System.err.println("usage: NmsUsage --patched <patched.jar> [--classpath <bridge and libraries>] [--all] <plugin.jar or folder>...");
            System.exit(2);
        }
        List<URL> urls = new ArrayList<>();
        urls.add(patched.toUri().toURL());
        for (String entry : classpath.split(File.pathSeparator)) {
            if (!entry.isEmpty()) {
                urls.add(Path.of(entry).toUri().toURL());
            }
        }
        try (URLClassLoader loader = new URLClassLoader(urls.toArray(new URL[0]), ClassLoader.getPlatformClassLoader())) {
            NmsUsage usage = new NmsUsage(loader, readPatches(patched));
            for (Path plugin : plugins) {
                Result result = usage.scan(plugin);
                System.out.println("== " + plugin.getFileName() + ": resolved " + result.resolved.size() + ", patched " + result.patched.size() + ", missing " + result.missing.size());
                result.missing.forEach(m -> System.out.println("  missing " + m));
                result.patched.forEach(m -> System.out.println("  patched " + m));
                if (all) {
                    result.resolved.forEach(m -> System.out.println("  resolved " + m));
                }
            }
        }
    }
}
