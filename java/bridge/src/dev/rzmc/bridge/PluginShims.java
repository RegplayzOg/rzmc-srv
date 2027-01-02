package dev.rzmc.bridge;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.net.MalformedURLException;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.List;
import javax.tools.JavaCompiler;
import javax.tools.ToolProvider;

final class PluginShims {
    private static final String WORLDEDIT_ADAPTER = "dev.rzmc.shim.worldedit.RzmcWeAdapter";

    private PluginShims() {
    }

    static List<URL> extraUrls(String pluginName, File pluginJar, File pluginsFolder) {
        List<URL> out = new ArrayList<>();
        if (pluginName.equals("WorldEdit")) {
            File jar = compileResource("shims/worldedit/RzmcWeAdapter.java", "dev/rzmc/shim/worldedit/RzmcWeAdapter.java", "worldedit", pluginJar, pluginsFolder);
            if (jar != null) {
                try {
                    out.add(jar.toURI().toURL());
                } catch (MalformedURLException ignored) {
                }
                if (System.getProperty("worldedit.bukkit.adapter") == null) {
                    System.setProperty("worldedit.bukkit.adapter", WORLDEDIT_ADAPTER);
                }
            }
        }
        return out;
    }

    private static File compileResource(String resource, String sourcePath, String tag, File pluginJar, File pluginsFolder) {
        try {
            byte[] source;
            try (InputStream in = PluginShims.class.getClassLoader().getResourceAsStream(resource)) {
                if (in == null) {
                    return null;
                }
                source = in.readAllBytes();
            }
            MessageDigest md = MessageDigest.getInstance("SHA-1");
            md.update(source);
            md.update(Long.toString(pluginJar.length()).getBytes(StandardCharsets.UTF_8));
            md.update(Long.toString(pluginJar.lastModified()).getBytes(StandardCharsets.UTF_8));
            md.update(System.getProperty("java.class.path", "").getBytes(StandardCharsets.UTF_8));
            StringBuilder hex = new StringBuilder();
            for (byte b : md.digest()) {
                hex.append(String.format("%02x", b));
            }
            File root = new File(pluginsFolder.getAbsoluteFile().getParentFile(), "cache" + File.separator + "rzmc-shims");
            File jar = new File(root, tag + "-" + hex.substring(0, 16) + ".jar");
            if (jar.isFile()) {
                return jar;
            }
            JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
            if (compiler == null) {
                Rzmc.logServer(2, "[RzmcShims] no system Java compiler, skipping " + tag + " adapter");
                return null;
            }
            Path work = Files.createTempDirectory("rzmc-shim-" + tag);
            Path src = work.resolve(sourcePath);
            Files.createDirectories(src.getParent());
            Files.write(src, source);
            Path classes = work.resolve("classes");
            Files.createDirectories(classes);
            String cp = pluginJar.getAbsolutePath() + File.pathSeparator + System.getProperty("java.class.path", "");
            ByteArrayOutputStream err = new ByteArrayOutputStream();
            int rc = compiler.run(null, err, err, "-nowarn", "-proc:none", "-cp", cp, "-d", classes.toString(), src.toString());
            if (rc != 0) {
                Rzmc.logServer(2, "[RzmcShims] failed to compile " + tag + " adapter: " + err.toString(StandardCharsets.UTF_8));
                deleteTree(work);
                return null;
            }
            Files.createDirectories(root.toPath());
            try (java.util.jar.JarOutputStream jos = new java.util.jar.JarOutputStream(Files.newOutputStream(jar.toPath()))) {
                try (var walk = Files.walk(classes)) {
                    for (Path p : (Iterable<Path>) walk.filter(Files::isRegularFile)::iterator) {
                        jos.putNextEntry(new java.util.jar.JarEntry(classes.relativize(p).toString().replace(File.separatorChar, '/')));
                        Files.copy(p, jos);
                        jos.closeEntry();
                    }
                }
            }
            deleteTree(work);
            return jar;
        } catch (Exception e) {
            Rzmc.logServer(2, "[RzmcShims] " + tag + " adapter unavailable: " + e);
            return null;
        }
    }

    private static void deleteTree(Path root) {
        try (var walk = Files.walk(root)) {
            walk.sorted(java.util.Comparator.reverseOrder()).forEach(p -> p.toFile().delete());
        } catch (IOException ignored) {
        }
    }
}
