package net.minecraft.network.chat;

import com.google.gson.JsonObject;

public final class Style {
    public static final Style EMPTY = new Style(null, null, null, null, null, null, null, null);

    private final TextColor color;
    private final Integer shadow;
    private final Boolean bold;
    private final Boolean italic;
    private final Boolean underlined;
    private final Boolean strikethrough;
    private final Boolean obfuscated;
    private final FontDescription font;

    private Style(TextColor color, Integer shadow, Boolean bold, Boolean italic, Boolean underlined, Boolean strikethrough, Boolean obfuscated, FontDescription font) {
        this.color = color;
        this.shadow = shadow;
        this.bold = bold;
        this.italic = italic;
        this.underlined = underlined;
        this.strikethrough = strikethrough;
        this.obfuscated = obfuscated;
        this.font = font;
    }

    public Style withColor(TextColor c) {
        return new Style(c, shadow, bold, italic, underlined, strikethrough, obfuscated, font);
    }

    public Style withShadowColor(int argb) {
        return new Style(color, argb, bold, italic, underlined, strikethrough, obfuscated, font);
    }

    public Style withBold(Boolean v) {
        return new Style(color, shadow, v, italic, underlined, strikethrough, obfuscated, font);
    }

    public Style withItalic(Boolean v) {
        return new Style(color, shadow, bold, v, underlined, strikethrough, obfuscated, font);
    }

    public Style withUnderlined(Boolean v) {
        return new Style(color, shadow, bold, italic, v, strikethrough, obfuscated, font);
    }

    public Style withStrikethrough(Boolean v) {
        return new Style(color, shadow, bold, italic, underlined, v, obfuscated, font);
    }

    public Style withObfuscated(Boolean v) {
        return new Style(color, shadow, bold, italic, underlined, strikethrough, v, font);
    }

    public Style withFont(FontDescription f) {
        return new Style(color, shadow, bold, italic, underlined, strikethrough, obfuscated, f);
    }

    public boolean isEmpty() {
        return color == null && shadow == null && bold == null && italic == null && underlined == null && strikethrough == null && obfuscated == null && font == null;
    }

    void writeTo(JsonObject o) {
        if (color != null) {
            o.addProperty("color", color.serialize());
        }
        if (shadow != null) {
            o.addProperty("shadow_color", shadow);
        }
        if (bold != null) {
            o.addProperty("bold", bold);
        }
        if (italic != null) {
            o.addProperty("italic", italic);
        }
        if (underlined != null) {
            o.addProperty("underlined", underlined);
        }
        if (strikethrough != null) {
            o.addProperty("strikethrough", strikethrough);
        }
        if (obfuscated != null) {
            o.addProperty("obfuscated", obfuscated);
        }
        if (font != null) {
            o.addProperty("font", font.id().toString());
        }
    }
}
