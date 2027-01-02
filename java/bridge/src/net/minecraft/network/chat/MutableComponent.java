package net.minecraft.network.chat;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.network.chat.contents.objects.ObjectInfo;

public class MutableComponent implements Component {
    static final int LITERAL = 0;
    static final int TRANSLATABLE = 1;
    static final int KEYBIND = 2;
    static final int OBJECT = 3;

    private final int kind;
    private final String value;
    private final ObjectInfo info;
    private Style style = Style.EMPTY;
    private final List<Component> siblings = new ArrayList<>();

    MutableComponent(int kind, String value, ObjectInfo info) {
        this.kind = kind;
        this.value = value;
        this.info = info;
    }

    public MutableComponent append(Component other) {
        siblings.add(other);
        return this;
    }

    public MutableComponent setStyle(Style style) {
        this.style = style;
        return this;
    }

    public Style getStyle() {
        return style;
    }

    public List<Component> getSiblings() {
        return siblings;
    }

    public JsonObject toJsonObject() {
        JsonObject o = new JsonObject();
        switch (kind) {
            case TRANSLATABLE -> o.addProperty("translate", value);
            case KEYBIND -> o.addProperty("keybind", value);
            case OBJECT -> {
                if (info != null) {
                    info.rzmcWrite(o);
                }
            }
            default -> o.addProperty("text", value);
        }
        style.writeTo(o);
        if (!siblings.isEmpty()) {
            JsonArray extra = new JsonArray();
            for (Component c : siblings) {
                if (c instanceof MutableComponent m) {
                    extra.add(m.toJsonObject());
                } else {
                    extra.add(JsonParser.parseString(c.rzmcJson()));
                }
            }
            o.add("extra", extra);
        }
        return o;
    }

    @Override
    public String rzmcJson() {
        return toJsonObject().toString();
    }

    @Override
    public String toString() {
        return rzmcJson();
    }
}
