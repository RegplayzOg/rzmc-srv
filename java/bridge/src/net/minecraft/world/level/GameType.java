package net.minecraft.world.level;

public enum GameType {
    SURVIVAL(0),
    CREATIVE(1),
    ADVENTURE(2),
    SPECTATOR(3);

    private final int id;

    GameType(int id) {
        this.id = id;
    }

    public int getId() {
        return id;
    }

    public static GameType byId(int id) {
        for (GameType t : values()) {
            if (t.id == id) {
                return t;
            }
        }
        return SURVIVAL;
    }
}
