package dev.rzmc.bridge;

public final class Ops {
    private Ops() {
    }

    public static String call(String name, String... args) {
        String r = Natives.op(name, args);
        if (r == null && !name.endsWith(".call")) {
            Missing.hit("op " + name);
        }
        return r;
    }

    public static boolean flag(String name, String... args) {
        String r = Natives.op(name, args);
        return r != null && (r.equals("true") || r.equals("1"));
    }

    public static int integer(String name, int def, String... args) {
        String r = Natives.op(name, args);
        if (r == null || r.isEmpty()) {
            return def;
        }
        try {
            return Integer.parseInt(r);
        } catch (NumberFormatException e) {
            return def;
        }
    }

    public static double number(String name, double def, String... args) {
        String r = Natives.op(name, args);
        if (r == null || r.isEmpty()) {
            return def;
        }
        try {
            return Double.parseDouble(r);
        } catch (NumberFormatException e) {
            return def;
        }
    }
}
