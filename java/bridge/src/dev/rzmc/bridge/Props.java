package dev.rzmc.bridge;

public final class Props {
    private Props() {
    }

    public static Object forward(String owner, String method, String sig, Object[] args, Class<?> rt, Class<?> elem) {
        int bar = owner.indexOf('|');
        String kind = bar < 0 ? owner : owner.substring(0, bar);
        String rest = bar < 0 ? "" : owner.substring(bar + 1);
        String[] owners = rest.isEmpty() ? new String[0] : rest.split("[|]", -1);
        String[] enc = Wire.encodeAll(args);
        String[] all = new String[owners.length + 1 + enc.length];
        System.arraycopy(owners, 0, all, 0, owners.length);
        all[owners.length] = method;
        System.arraycopy(enc, 0, all, owners.length + 1, enc.length);
        String r = Natives.op(kind + ".call", all);
        if (r == null) {
            Missing.hit(sig);
        }
        return Wire.decode(r, rt, elem);
    }

    public static Object soft(String sig, Class<?> rt) {
        Missing.hit(sig);
        return Bag.defaultFor(rt);
    }
}
