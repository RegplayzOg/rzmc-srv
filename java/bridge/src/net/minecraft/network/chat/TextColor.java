package net.minecraft.network.chat;

public final class TextColor {
    private final int rgb;

    private TextColor(int rgb) {
        this.rgb = rgb & 0xFFFFFF;
    }

    public static TextColor fromRgb(int rgb) {
        return new TextColor(rgb);
    }

    public int getValue() {
        return rgb;
    }

    public String serialize() {
        return String.format("#%06x", rgb);
    }

    @Override
    public String toString() {
        return serialize();
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof TextColor c && c.rgb == rgb;
    }

    @Override
    public int hashCode() {
        return rgb;
    }
}
