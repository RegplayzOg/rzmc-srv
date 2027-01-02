package dev.rzmc.bridge;

public final class Natives {
    private Natives() {
    }

    public static native void log(int level, String message);
    public static native String serverString(int key);
    public static native int serverInt(int key);
    public static native void setListening(int kind, boolean on);
    public static native void setListeningClass(String name, boolean on);
    public static native String op(String name, String[] args);
    public static native void registerCommand(String name, String plugin, String description, String usage, String permission, String[] aliases);
    public static native void unregisterCommands(String plugin);
    public static native boolean dispatchVanilla(boolean console, long hi, long lo, String line);
    public static native void broadcast(String json);
    public static native void consoleMessage(String json);

    public static native long[] playerUuids();
    public static native String playerName(long hi, long lo);
    public static native void playerSend(long hi, long lo, String json, int slot);
    public static native boolean playerHostPermission(long hi, long lo, String permission);
    public static native boolean playerIsOp(long hi, long lo);
    public static native void playerSetOp(long hi, long lo, boolean op);
    public static native String playerLocation(long hi, long lo, double[] out);
    public static native boolean playerTeleport(long hi, long lo, String world, double x, double y, double z, float yaw, float pitch);
    public static native int playerGameMode(long hi, long lo);
    public static native void playerSetGameMode(long hi, long lo, int mode);
    public static native double playerHealth(long hi, long lo);
    public static native void playerSetHealth(long hi, long lo, double health);
    public static native int playerFood(long hi, long lo);
    public static native void playerKick(long hi, long lo, String json);
    public static native String playerItemId(long hi, long lo, int slot);
    public static native int playerItemCount(long hi, long lo, int slot);
    public static native void playerSetItem(long hi, long lo, int slot, String id, int count);
    public static native int playerHeldSlot(long hi, long lo);
    public static native void playerSetHeldSlot(long hi, long lo, int slot);
    public static native String playerAddress(long hi, long lo);

    public static native String[] worldNames();
    public static native int blockState(String world, int x, int y, int z);
    public static native boolean setBlockState(String world, int x, int y, int z, int state);
    public static native String stateName(int state);
    public static native int stateFromName(String name);
    public static native int defaultState(String block);
    public static native long worldTime(String world);
    public static native void setWorldTime(String world, long time);
    public static native long worldFullTime(String world);
    public static native int worldInt(String world, int key);
    public static native int highestY(String world, int x, int z);
    public static native void worldSpawn(String world, double[] out);
    public static native long[] worldPlayers(String world);
    public static native void setWeather(String world, int weather);

    public static native String entityInfo(long hi, long lo, double[] out);
    public static native String[] registryKeys(String registry);

    public static native int netPoll(java.nio.ByteBuffer out, long timeoutMillis);
    public static native int netPush(java.nio.ByteBuffer in, int length);
}
