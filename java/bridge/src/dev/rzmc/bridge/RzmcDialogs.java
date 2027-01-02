package dev.rzmc.bridge;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import io.papermc.paper.connection.PlayerCommonConnection;
import io.papermc.paper.connection.PlayerConfigurationConnection;
import io.papermc.paper.dialog.Dialog;
import net.kyori.adventure.audience.Audience;
import io.papermc.paper.dialog.DialogResponseView;
import io.papermc.paper.event.player.PlayerCustomClickEvent;
import io.papermc.paper.registry.TypedKey;
import io.papermc.paper.registry.data.dialog.ActionButton;
import io.papermc.paper.registry.data.dialog.DialogBase;
import io.papermc.paper.registry.data.dialog.DialogInstancesProvider;
import io.papermc.paper.registry.data.dialog.DialogRegistryEntry;
import io.papermc.paper.registry.data.dialog.action.DialogAction;
import io.papermc.paper.registry.data.dialog.action.DialogActionCallback;
import io.papermc.paper.registry.data.dialog.body.DialogBody;
import io.papermc.paper.registry.data.dialog.body.ItemDialogBody;
import io.papermc.paper.registry.data.dialog.body.PlainMessageDialogBody;
import io.papermc.paper.registry.data.dialog.input.BooleanDialogInput;
import io.papermc.paper.registry.data.dialog.input.DialogInput;
import io.papermc.paper.registry.data.dialog.input.NumberRangeDialogInput;
import io.papermc.paper.registry.data.dialog.input.SingleOptionDialogInput;
import io.papermc.paper.registry.data.dialog.input.TextDialogInput;
import io.papermc.paper.registry.data.dialog.type.ConfirmationType;
import io.papermc.paper.registry.data.dialog.type.DialogListType;
import io.papermc.paper.registry.data.dialog.type.DialogType;
import io.papermc.paper.registry.data.dialog.type.MultiActionType;
import io.papermc.paper.registry.data.dialog.type.NoticeType;
import io.papermc.paper.registry.data.dialog.type.ServerLinksType;
import io.papermc.paper.registry.set.RegistryKeySet;
import io.papermc.paper.registry.set.RegistrySet;
import io.papermc.paper.registry.set.RegistryValueSet;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;
import net.kyori.adventure.dialog.DialogLike;
import net.kyori.adventure.key.Key;
import net.kyori.adventure.nbt.api.BinaryTagHolder;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.event.ClickCallback;
import net.kyori.adventure.text.event.ClickEvent;
import net.kyori.adventure.text.serializer.gson.GsonComponentSerializer;
import org.bukkit.Keyed;
import org.bukkit.NamespacedKey;
import org.bukkit.inventory.ItemStack;

public final class RzmcDialogs implements DialogInstancesProvider {
    private static final GsonComponentSerializer GSON = GsonComponentSerializer.gson();
    private static final Key CALLBACK_ID = Key.key("rzmc", "dialog_callback");
    private static final String CALLBACK_TAG = "rzmc_callback";
    private static final Map<String, Callback> CALLBACKS = new ConcurrentHashMap<>();
    private static final AtomicLong INLINE = new AtomicLong();

    private static final class Callback {
        final DialogActionCallback callback;
        final long expires;
        int uses;

        Callback(DialogActionCallback callback, long expires, int uses) {
            this.callback = callback;
            this.expires = expires;
            this.uses = uses;
        }
    }

    record Base(Component title, Component externalTitle, boolean canCloseWithEscape, boolean pause, DialogBase.DialogAfterAction afterAction, List<DialogBody> body, List<DialogInput> inputs) implements DialogBase {
    }

    record Button(Component label, Component tooltip, int width, DialogAction action) implements ActionButton {
    }

    record Command(String template) implements DialogAction.CommandTemplateAction {
    }

    record Static(ClickEvent<?> value) implements DialogAction.StaticAction {
    }

    record Custom(Key id, BinaryTagHolder additions) implements DialogAction.CustomClickAction {
    }

    record Plain(Component contents, int width) implements PlainMessageDialogBody {
    }

    record Item(ItemStack item, PlainMessageDialogBody description, boolean showDecorations, boolean showTooltip, int width, int height) implements ItemDialogBody {
    }

    record Bool(String key, Component label, boolean initial, String onTrue, String onFalse) implements BooleanDialogInput {
    }

    record Range(String key, int width, Component label, String labelFormat, float start, float end, Float initial, Float step) implements NumberRangeDialogInput {
    }

    record Option(String id, Component display, boolean initial) implements SingleOptionDialogInput.OptionEntry {
    }

    record Single(String key, int width, List<SingleOptionDialogInput.OptionEntry> entries, Component label, boolean labelVisible) implements SingleOptionDialogInput {
    }

    record Multiline(Integer maxLines, Integer height) implements TextDialogInput.MultilineOptions {
    }

    record Text(String key, int width, Component label, boolean labelVisible, String initial, int maxLength, TextDialogInput.MultilineOptions multiline) implements TextDialogInput {
    }

    record Confirmation(ActionButton yesButton, ActionButton noButton) implements ConfirmationType {
    }

    record ListType(RegistrySet<Dialog> dialogs, ActionButton exitAction, int columns, int buttonWidth) implements DialogListType {
    }

    record Multi(List<ActionButton> actions, ActionButton exitAction, int columns) implements MultiActionType {
    }

    record Notice(ActionButton action) implements NoticeType {
    }

    record Links(ActionButton exitAction, int columns, int buttonWidth) implements ServerLinksType {
    }

    @Override
    public DialogBase.Builder dialogBaseBuilder(Component title) {
        return new DialogBase.Builder() {
            Component external;
            boolean escape = true;
            boolean pause = true;
            DialogBase.DialogAfterAction after = DialogBase.DialogAfterAction.CLOSE;
            List<DialogBody> body = List.of();
            List<DialogInput> inputs = List.of();

            @Override
            public DialogBase.Builder externalTitle(Component value) {
                external = value;
                return this;
            }

            @Override
            public DialogBase.Builder canCloseWithEscape(boolean value) {
                escape = value;
                return this;
            }

            @Override
            public DialogBase.Builder pause(boolean value) {
                pause = value;
                return this;
            }

            @Override
            public DialogBase.Builder afterAction(DialogBase.DialogAfterAction value) {
                after = value;
                return this;
            }

            @Override
            public DialogBase.Builder body(List<? extends DialogBody> value) {
                body = List.copyOf(value);
                return this;
            }

            @Override
            public DialogBase.Builder inputs(List<? extends DialogInput> value) {
                inputs = List.copyOf(value);
                return this;
            }

            @Override
            public DialogBase build() {
                return new Base(title, external, escape, pause, after, body, inputs);
            }
        };
    }

    @Override
    public ActionButton.Builder actionButtonBuilder(Component label) {
        return new ActionButton.Builder() {
            Component tooltip;
            int width = 150;
            DialogAction action;

            @Override
            public ActionButton.Builder tooltip(Component value) {
                tooltip = value;
                return this;
            }

            @Override
            public ActionButton.Builder width(int value) {
                width = value;
                return this;
            }

            @Override
            public ActionButton.Builder action(DialogAction value) {
                action = value;
                return this;
            }

            @Override
            public ActionButton build() {
                return new Button(label, tooltip, width, action);
            }
        };
    }

    @Override
    public DialogAction.CustomClickAction register(DialogActionCallback callback, ClickCallback.Options options) {
        long now = System.currentTimeMillis();
        CALLBACKS.values().removeIf(c -> c.expires < now);
        Duration life = options.lifetime();
        long millis = life.compareTo(Duration.ofDays(3650)) > 0 ? Duration.ofDays(3650).toMillis() : life.toMillis();
        String id = UUID.randomUUID().toString();
        CALLBACKS.put(id, new Callback(callback, now + millis, options.uses()));
        return new Custom(CALLBACK_ID, BinaryTagHolder.binaryTagHolder("{" + CALLBACK_TAG + ":\"" + id + "\"}"));
    }

    @Override
    public DialogAction.StaticAction staticAction(ClickEvent<?> value) {
        return new Static(value);
    }

    @Override
    public DialogAction.CommandTemplateAction commandTemplate(String template) {
        return new Command(template);
    }

    @Override
    public DialogAction.CustomClickAction customClick(Key id, BinaryTagHolder additions) {
        return new Custom(id, additions);
    }

    @Override
    public ItemDialogBody.Builder itemDialogBodyBuilder(ItemStack item) {
        return new ItemDialogBody.Builder() {
            PlainMessageDialogBody description;
            boolean decorations = true;
            boolean tooltip = true;
            int width = 16;
            int height = 16;

            @Override
            public ItemDialogBody.Builder description(PlainMessageDialogBody value) {
                description = value;
                return this;
            }

            @Override
            public ItemDialogBody.Builder showDecorations(boolean value) {
                decorations = value;
                return this;
            }

            @Override
            public ItemDialogBody.Builder showTooltip(boolean value) {
                tooltip = value;
                return this;
            }

            @Override
            public ItemDialogBody.Builder width(int value) {
                width = value;
                return this;
            }

            @Override
            public ItemDialogBody.Builder height(int value) {
                height = value;
                return this;
            }

            @Override
            public ItemDialogBody build() {
                return new Item(item.clone(), description, decorations, tooltip, width, height);
            }
        };
    }

    @Override
    public PlainMessageDialogBody plainMessageDialogBody(Component contents) {
        return new Plain(contents, 200);
    }

    @Override
    public PlainMessageDialogBody plainMessageDialogBody(Component contents, int width) {
        return new Plain(contents, width);
    }

    @Override
    public BooleanDialogInput.Builder booleanBuilder(String key, Component label) {
        return new BooleanDialogInput.Builder() {
            boolean initial;
            String onTrue = "true";
            String onFalse = "false";

            @Override
            public BooleanDialogInput.Builder initial(boolean value) {
                initial = value;
                return this;
            }

            @Override
            public BooleanDialogInput.Builder onTrue(String value) {
                onTrue = value;
                return this;
            }

            @Override
            public BooleanDialogInput.Builder onFalse(String value) {
                onFalse = value;
                return this;
            }

            @Override
            public BooleanDialogInput build() {
                return new Bool(key, label, initial, onTrue, onFalse);
            }
        };
    }

    @Override
    public NumberRangeDialogInput.Builder numberRangeBuilder(String key, Component label, float start, float end) {
        return new NumberRangeDialogInput.Builder() {
            int width = 200;
            String format = "options.generic_value";
            Float initial;
            Float step;

            @Override
            public NumberRangeDialogInput.Builder width(int value) {
                width = value;
                return this;
            }

            @Override
            public NumberRangeDialogInput.Builder labelFormat(String value) {
                format = value;
                return this;
            }

            @Override
            public NumberRangeDialogInput.Builder initial(Float value) {
                initial = value;
                return this;
            }

            @Override
            public NumberRangeDialogInput.Builder step(Float value) {
                step = value;
                return this;
            }

            @Override
            public NumberRangeDialogInput build() {
                return new Range(key, width, label, format, start, end, initial, step);
            }
        };
    }

    @Override
    public SingleOptionDialogInput.Builder singleOptionBuilder(String key, Component label, List<SingleOptionDialogInput.OptionEntry> entries) {
        return new SingleOptionDialogInput.Builder() {
            int width = 200;
            boolean visible = true;

            @Override
            public SingleOptionDialogInput.Builder width(int value) {
                width = value;
                return this;
            }

            @Override
            public SingleOptionDialogInput.Builder labelVisible(boolean value) {
                visible = value;
                return this;
            }

            @Override
            public SingleOptionDialogInput build() {
                return new Single(key, width, List.copyOf(entries), label, visible);
            }
        };
    }

    @Override
    public SingleOptionDialogInput.OptionEntry singleOptionEntry(String id, Component display, boolean initial) {
        return new Option(id, display, initial);
    }

    @Override
    public TextDialogInput.Builder textBuilder(String key, Component label) {
        return new TextDialogInput.Builder() {
            int width = 200;
            boolean visible = true;
            String initial = "";
            int maxLength = 32;
            TextDialogInput.MultilineOptions multiline;

            @Override
            public TextDialogInput.Builder width(int value) {
                width = value;
                return this;
            }

            @Override
            public TextDialogInput.Builder labelVisible(boolean value) {
                visible = value;
                return this;
            }

            @Override
            public TextDialogInput.Builder initial(String value) {
                initial = value;
                return this;
            }

            @Override
            public TextDialogInput.Builder maxLength(int value) {
                maxLength = value;
                return this;
            }

            @Override
            public TextDialogInput.Builder multiline(TextDialogInput.MultilineOptions value) {
                multiline = value;
                return this;
            }

            @Override
            public TextDialogInput build() {
                return new Text(key, width, label, visible, initial, maxLength, multiline);
            }
        };
    }

    @Override
    public TextDialogInput.MultilineOptions multilineOptions(Integer maxLines, Integer height) {
        return new Multiline(maxLines, height);
    }

    @Override
    public ConfirmationType confirmation(ActionButton yes, ActionButton no) {
        return new Confirmation(yes, no);
    }

    @Override
    public DialogListType.Builder dialogList(RegistrySet<Dialog> dialogs) {
        return new DialogListType.Builder() {
            ActionButton exit;
            int columns = 2;
            int buttonWidth = 150;

            @Override
            public DialogListType.Builder exitAction(ActionButton value) {
                exit = value;
                return this;
            }

            @Override
            public DialogListType.Builder columns(int value) {
                columns = value;
                return this;
            }

            @Override
            public DialogListType.Builder buttonWidth(int value) {
                buttonWidth = value;
                return this;
            }

            @Override
            public DialogListType build() {
                return new ListType(dialogs, exit, columns, buttonWidth);
            }
        };
    }

    @Override
    public MultiActionType.Builder multiAction(List<ActionButton> actions) {
        return new MultiActionType.Builder() {
            ActionButton exit;
            int columns = 2;

            @Override
            public MultiActionType.Builder exitAction(ActionButton value) {
                exit = value;
                return this;
            }

            @Override
            public MultiActionType.Builder columns(int value) {
                columns = value;
                return this;
            }

            @Override
            public MultiActionType build() {
                return new Multi(List.copyOf(actions), exit, columns);
            }
        };
    }

    @Override
    public NoticeType notice() {
        return new Notice(new Button(Component.translatable("gui.ok"), null, 150, null));
    }

    @Override
    public NoticeType notice(ActionButton action) {
        return new Notice(action);
    }

    @Override
    public ServerLinksType serverLinks(ActionButton exit, int columns, int buttonWidth) {
        return new Links(exit, columns, buttonWidth);
    }

    static final class Inline implements Dialog {
        private final NamespacedKey key = new NamespacedKey("rzmc", "inline_" + INLINE.incrementAndGet());
        final DialogBase base;
        final DialogType type;

        Inline(DialogBase base, DialogType type) {
            this.base = base;
            this.type = type;
        }

        @Override
        public NamespacedKey getKey() {
            return key;
        }

        @Override
        public boolean is(TypedKey<Dialog> other) {
            return other.key().asString().equals(key.asString());
        }

        @Override
        public boolean is(Key other) {
            return other.asString().equals(key.asString());
        }

        @Override
        public boolean is(io.papermc.paper.registry.tag.TagKey<Dialog> tag) {
            return false;
        }
    }

    static final class EntryBuilder implements DialogRegistryEntry.Builder {
        private DialogBase base;
        private DialogType type;

        @Override
        public io.papermc.paper.registry.set.RegistryValueSetBuilder<Dialog, DialogRegistryEntry.Builder> registryValueSet() {
            List<Dialog> made = new ArrayList<>();
            return new io.papermc.paper.registry.set.RegistryValueSetBuilder<Dialog, DialogRegistryEntry.Builder>() {
                @Override
                public io.papermc.paper.registry.set.RegistryValueSetBuilder<Dialog, DialogRegistryEntry.Builder> add(java.util.function.Consumer<io.papermc.paper.registry.RegistryBuilderFactory<Dialog, ? extends DialogRegistryEntry.Builder>> value) {
                    made.add(create(value));
                    return this;
                }

                @Override
                public RegistryValueSet<Dialog> build() {
                    return RegistrySet.valueSet(io.papermc.paper.registry.RegistryKey.DIALOG, made);
                }
            };
        }

        @Override
        public DialogRegistryEntry.Builder base(DialogBase value) {
            base = value;
            return this;
        }

        @Override
        public DialogRegistryEntry.Builder type(DialogType value) {
            type = value;
            return this;
        }

        @Override
        public DialogBase base() {
            return base;
        }

        @Override
        public DialogType type() {
            return type;
        }
    }

    static Dialog create(java.util.function.Consumer<io.papermc.paper.registry.RegistryBuilderFactory<Dialog, ? extends DialogRegistryEntry.Builder>> consumer) {
        EntryBuilder builder = new EntryBuilder();
        consumer.accept(new io.papermc.paper.registry.RegistryBuilderFactory<Dialog, EntryBuilder>() {
            @Override
            public EntryBuilder empty() {
                return builder;
            }

            @Override
            public EntryBuilder copyFrom(TypedKey<Dialog> key) {
                throw new UnsupportedOperationException("Rzmc cannot copy the dialog " + key.key().asString() + " yet");
            }
        });
        if (builder.base == null || builder.type == null) {
            throw new IllegalStateException("A dialog needs both a base and a type");
        }
        return new Inline(builder.base, builder.type);
    }

    static String inlineSnbt(DialogLike dialog) {
        if (dialog instanceof Inline inline) {
            return Snbt.write(encode(inline));
        }
        throw new UnsupportedOperationException("Rzmc can only show inline dialogs during configuration");
    }

    static void show(UUID player, DialogLike dialog) {
        if (dialog instanceof Inline inline) {
            Ops.call("player.show_dialog", player.toString(), Snbt.write(encode(inline)));
        } else if (dialog instanceof Keyed keyed) {
            Ops.call("player.show_dialog", player.toString(), "#" + keyed.getKey().asString());
        } else {
            throw new UnsupportedOperationException("Rzmc cannot show a " + dialog.getClass().getName());
        }
    }

    private static Object tree(JsonElement e) {
        if (e.isJsonObject()) {
            Map<String, Object> out = new LinkedHashMap<>();
            for (Map.Entry<String, JsonElement> entry : e.getAsJsonObject().entrySet()) {
                if (!entry.getValue().isJsonNull()) {
                    out.put(entry.getKey(), tree(entry.getValue()));
                }
            }
            return out;
        }
        if (e.isJsonArray()) {
            List<Object> out = new ArrayList<>();
            for (JsonElement child : e.getAsJsonArray()) {
                out.add(tree(child));
            }
            return out;
        }
        if (e.getAsJsonPrimitive().isBoolean()) {
            return e.getAsBoolean();
        }
        if (e.getAsJsonPrimitive().isNumber()) {
            String n = e.getAsString();
            if (n.indexOf('.') >= 0 || n.indexOf('e') >= 0 || n.indexOf('E') >= 0) {
                return e.getAsDouble();
            }
            long value = e.getAsLong();
            if (value >= Integer.MIN_VALUE && value <= Integer.MAX_VALUE) {
                return (int) value;
            }
            return value;
        }
        return e.getAsString();
    }

    private static Object text(Component c) {
        return tree(GSON.serializeToTree(c));
    }

    private static Map<String, Object> node(Object... pairs) {
        Map<String, Object> out = new LinkedHashMap<>();
        for (int i = 0; i < pairs.length; i += 2) {
            if (pairs[i + 1] != null) {
                out.put((String) pairs[i], pairs[i + 1]);
            }
        }
        return out;
    }

    private static Map<String, Object> encode(Inline dialog) {
        DialogBase base = dialog.base;
        DialogBase.DialogAfterAction after = base.afterAction();
        Map<String, Object> out = node(
            "title", text(base.title()),
            "external_title", base.externalTitle() == null ? null : text(base.externalTitle()),
            "can_close_with_escape", base.canCloseWithEscape(),
            "pause", base.pause() && after != DialogBase.DialogAfterAction.NONE,
            "after_action", DialogBase.DialogAfterAction.NAMES.key(after),
            "body", base.body().stream().map(RzmcDialogs::body).toList(),
            "inputs", base.inputs().stream().map(RzmcDialogs::input).toList());
        DialogType type = dialog.type;
        if (type instanceof NoticeType t) {
            out.put("type", "minecraft:notice");
            out.put("action", button(t.action()));
        } else if (type instanceof ConfirmationType t) {
            out.put("type", "minecraft:confirmation");
            out.put("yes", button(t.yesButton()));
            out.put("no", button(t.noButton()));
        } else if (type instanceof MultiActionType t) {
            out.put("type", "minecraft:multi_action");
            out.put("actions", t.actions().stream().map(RzmcDialogs::button).toList());
            putExit(out, t.exitAction());
            out.put("columns", t.columns());
        } else if (type instanceof ServerLinksType t) {
            out.put("type", "minecraft:server_links");
            putExit(out, t.exitAction());
            out.put("columns", t.columns());
            out.put("button_width", t.buttonWidth());
        } else if (type instanceof DialogListType t) {
            out.put("type", "minecraft:dialog_list");
            out.put("dialogs", dialogs(t.dialogs()));
            putExit(out, t.exitAction());
            out.put("columns", t.columns());
            out.put("button_width", t.buttonWidth());
        } else {
            throw new UnsupportedOperationException("Unknown dialog type " + type);
        }
        return out;
    }

    private static void putExit(Map<String, Object> out, ActionButton exit) {
        if (exit != null) {
            out.put("exit_action", button(exit));
        }
    }

    private static List<Object> dialogs(RegistrySet<Dialog> set) {
        List<Object> out = new ArrayList<>();
        if (set instanceof RegistryKeySet<Dialog> keys) {
            for (TypedKey<Dialog> key : keys.values()) {
                out.add(key.key().asString());
            }
        } else if (set instanceof RegistryValueSet<Dialog> values) {
            for (Dialog d : values.values()) {
                out.add(d instanceof Inline inline ? encode(inline) : d.getKey().asString());
            }
        } else {
            throw new UnsupportedOperationException("Unknown dialog set " + set);
        }
        return out;
    }

    private static Map<String, Object> plain(PlainMessageDialogBody b) {
        return node("contents", text(b.contents()), "width", b.width());
    }

    private static Map<String, Object> body(DialogBody body) {
        if (body instanceof PlainMessageDialogBody b) {
            Map<String, Object> out = plain(b);
            out.put("type", "minecraft:plain_message");
            return out;
        }
        if (body instanceof ItemDialogBody b) {
            return node(
                "type", "minecraft:item",
                "item", tree(JsonParser.parseString(ItemCodec.itemJson(b.item()))),
                "description", b.description() == null ? null : plain(b.description()),
                "show_decorations", b.showDecorations(),
                "show_tooltip", b.showTooltip(),
                "width", b.width(),
                "height", b.height());
        }
        throw new UnsupportedOperationException("Unknown dialog body " + body);
    }

    private static Map<String, Object> input(DialogInput input) {
        if (input instanceof TextDialogInput i) {
            TextDialogInput.MultilineOptions m = i.multiline();
            return node(
                "type", "minecraft:text",
                "key", i.key(),
                "width", i.width(),
                "label", text(i.label()),
                "label_visible", i.labelVisible(),
                "initial", i.initial(),
                "max_length", i.maxLength(),
                "multiline", m == null ? null : node("max_lines", m.maxLines(), "height", m.height()));
        }
        if (input instanceof BooleanDialogInput i) {
            return node("type", "minecraft:boolean", "key", i.key(), "label", text(i.label()), "initial", i.initial(), "on_true", i.onTrue(), "on_false", i.onFalse());
        }
        if (input instanceof SingleOptionDialogInput i) {
            List<Object> options = new ArrayList<>();
            for (SingleOptionDialogInput.OptionEntry e : i.entries()) {
                options.add(node("id", e.id(), "display", e.display() == null ? null : text(e.display()), "initial", e.initial()));
            }
            return node("type", "minecraft:single_option", "key", i.key(), "width", i.width(), "options", options, "label", text(i.label()), "label_visible", i.labelVisible());
        }
        if (input instanceof NumberRangeDialogInput i) {
            return node("type", "minecraft:number_range", "key", i.key(), "width", i.width(), "label", text(i.label()), "label_format", i.labelFormat(), "start", i.start(), "end", i.end(), "initial", i.initial(), "step", i.step());
        }
        throw new UnsupportedOperationException("Unknown dialog input " + input);
    }

    private static Map<String, Object> button(ActionButton b) {
        return node("label", text(b.label()), "tooltip", b.tooltip() == null ? null : text(b.tooltip()), "width", b.width(), "action", b.action() == null ? null : action(b.action()));
    }

    private static Map<String, Object> action(DialogAction action) {
        if (action instanceof DialogAction.CommandTemplateAction a) {
            return node("type", "minecraft:dynamic/run_command", "template", a.template());
        }
        if (action instanceof DialogAction.CustomClickAction a) {
            return node("type", "minecraft:dynamic/custom", "id", a.id().asString(), "additions", a.additions() == null ? null : Snbt.compound(a.additions().string()));
        }
        if (action instanceof DialogAction.StaticAction a) {
            return click(a.value());
        }
        throw new UnsupportedOperationException("Unknown dialog action " + action);
    }

    private static Map<String, Object> click(ClickEvent<?> event) {
        if (event.payload() instanceof ClickEvent.Payload.Dialog d) {
            Object value = d.dialog() instanceof Inline inline ? encode(inline) : ((Keyed) d.dialog()).getKey().asString();
            return node("type", "minecraft:show_dialog", "dialog", value);
        }
        JsonObject json = GSON.serializeToTree(Component.empty().clickEvent(event)).getAsJsonObject();
        JsonObject click = json.getAsJsonObject("click_event");
        if (click == null) {
            throw new UnsupportedOperationException("Rzmc cannot use the click event " + event.action() + " in a dialog");
        }
        Map<String, Object> out = new LinkedHashMap<>();
        for (Map.Entry<String, JsonElement> entry : click.entrySet()) {
            if (entry.getKey().equals("action")) {
                out.put("type", "minecraft:" + entry.getValue().getAsString());
            } else if (entry.getKey().equals("payload") && entry.getValue().isJsonPrimitive()) {
                out.put("payload", Snbt.parse(entry.getValue().getAsString()));
            } else {
                out.put(entry.getKey(), tree(entry.getValue()));
            }
        }
        return out;
    }

    private record Response(BinaryTagHolder payload, Map<String, Object> values) implements DialogResponseView {
        @Override
        public String getText(String key) {
            return values.get(key) instanceof String s ? s : null;
        }

        @Override
        public Boolean getBoolean(String key) {
            return values.get(key) instanceof Number n ? n.doubleValue() != 0 : null;
        }

        @Override
        public Float getFloat(String key) {
            return values.get(key) instanceof Number n ? n.floatValue() : null;
        }
    }

    private static final class Click extends PlayerCustomClickEvent {
        private final BinaryTagHolder tag;
        private final DialogResponseView view;

        Click(Key id, PlayerCommonConnection connection, BinaryTagHolder tag, DialogResponseView view) {
            super(id, connection);
            this.tag = tag;
            this.view = view;
        }

        @Override
        public BinaryTagHolder getTag() {
            return tag;
        }

        @Override
        public DialogResponseView getDialogResponseView() {
            return view;
        }
    }

    static void click(String[] args) {
        PlayerCommonConnection connection;
        Audience audience;
        if (args[0].startsWith("@")) {
            PlayerConfigurationConnection configuring = RzmcConfiguration.connection(args[0].substring(1));
            if (configuring == null) {
                return;
            }
            connection = configuring;
            audience = configuring.getAudience();
        } else {
            RzmcPlayer player = Rzmc.player(UUID.fromString(args[0]));
            connection = player.getConnection();
            audience = player;
        }
        Key id = Key.key(args[1]);
        BinaryTagHolder tag = args[2].isEmpty() ? null : BinaryTagHolder.binaryTagHolder(args[2]);
        Map<String, Object> values = Snbt.compound(args[2]);
        DialogResponseView view = tag == null || !args[2].startsWith("{") ? null : new Response(tag, values);
        Rzmc.pluginManager().callEvent(new Click(id, connection, tag, view));
        if (view == null || !id.equals(CALLBACK_ID) || !(values.get(CALLBACK_TAG) instanceof String uuid)) {
            return;
        }
        Callback c = CALLBACKS.get(uuid);
        if (c == null) {
            return;
        }
        if (c.expires < System.currentTimeMillis() || c.uses == 0) {
            CALLBACKS.remove(uuid);
            return;
        }
        if (c.uses > 0 && --c.uses == 0) {
            CALLBACKS.remove(uuid);
        }
        c.callback.accept(view, audience);
    }
}
