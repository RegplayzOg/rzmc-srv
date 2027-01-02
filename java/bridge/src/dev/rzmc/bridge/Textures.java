package dev.rzmc.bridge;

import com.destroystokyo.paper.profile.ProfileProperty;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.lang.reflect.Proxy;
import java.net.MalformedURLException;
import java.net.URI;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import org.bukkit.profile.PlayerTextures;

public final class Textures {
    private Textures() {
    }

    private static URL url(JsonObject textures, String key) {
        if (textures == null || !textures.has(key)) {
            return null;
        }
        try {
            return URI.create(textures.getAsJsonObject(key).get("url").getAsString()).toURL();
        } catch (MalformedURLException | RuntimeException e) {
            return null;
        }
    }

    private static JsonObject decode(RzmcProfile p) {
        ProfileProperty prop = p.property("textures");
        if (prop == null) {
            return null;
        }
        try {
            JsonObject root = JsonParser.parseString(new String(Base64.getDecoder().decode(prop.getValue()), StandardCharsets.UTF_8)).getAsJsonObject();
            return root.has("textures") ? root.getAsJsonObject("textures") : null;
        } catch (RuntimeException e) {
            return null;
        }
    }

    public static PlayerTextures of(RzmcProfile p) {
        return (PlayerTextures) Proxy.newProxyInstance(Textures.class.getClassLoader(), new Class<?>[] {PlayerTextures.class}, (proxy, m, a) -> {
            JsonObject t = decode(p);
            switch (m.getName()) {
                case "isEmpty":
                    return t == null || t.size() == 0;
                case "getSkin":
                    return url(t, "SKIN");
                case "getCape":
                    return url(t, "CAPE");
                case "getSkinModel": {
                    boolean slim = t != null && t.has("SKIN") && t.getAsJsonObject("SKIN").has("metadata");
                    return slim ? PlayerTextures.SkinModel.SLIM : PlayerTextures.SkinModel.CLASSIC;
                }
                case "getTimestamp":
                    return 0L;
                case "isSigned":
                    return p.property("textures") != null && p.property("textures").getSignature() != null;
                case "setSkin":
                case "setCape":
                case "clear": {
                    JsonObject root = new JsonObject();
                    JsonObject tex = t == null ? new JsonObject() : t.deepCopy();
                    if (m.getName().equals("clear")) {
                        tex = new JsonObject();
                    } else {
                        String key = m.getName().equals("setSkin") ? "SKIN" : "CAPE";
                        if (a[0] == null) {
                            tex.remove(key);
                        } else {
                            JsonObject o = new JsonObject();
                            o.addProperty("url", a[0].toString());
                            if (a.length > 1 && a[1] == PlayerTextures.SkinModel.SLIM) {
                                JsonObject meta = new JsonObject();
                                meta.addProperty("model", "slim");
                                o.add("metadata", meta);
                            }
                            tex.add(key, o);
                        }
                    }
                    root.add("textures", tex);
                    p.put(new ProfileProperty("textures", Base64.getEncoder().encodeToString(root.toString().getBytes(StandardCharsets.UTF_8))));
                    return null;
                }
                case "toString":
                    return "CraftPlayerTextures" + t;
                case "hashCode":
                    return System.identityHashCode(proxy);
                case "equals":
                    return proxy == a[0];
                default:
                    return Props.soft("PlayerTextures#" + m.getName(), m.getReturnType());
            }
        });
    }

    public static void apply(RzmcProfile p, PlayerTextures textures) {
        if (textures.isEmpty()) {
            p.removeProperty("textures");
            return;
        }
        PlayerTextures cur = of(p);
        cur.clear();
        if (textures.getSkin() != null) {
            cur.setSkin(textures.getSkin(), textures.getSkinModel());
        }
        if (textures.getCape() != null) {
            cur.setCape(textures.getCape());
        }
    }
}
