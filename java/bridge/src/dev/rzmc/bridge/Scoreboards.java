package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenObjective;
import dev.rzmc.bridge.gen.GenScore;
import dev.rzmc.bridge.gen.GenScoreboard;
import dev.rzmc.bridge.gen.GenScoreboardManager;
import dev.rzmc.bridge.gen.GenTeam;
import io.papermc.paper.scoreboard.numbers.NumberFormat;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Collection;
import java.util.EnumMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import net.kyori.adventure.audience.Audience;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.format.NamedTextColor;
import net.kyori.adventure.text.format.TextColor;
import net.kyori.adventure.text.serializer.gson.GsonComponentSerializer;
import net.kyori.adventure.text.serializer.legacy.LegacyComponentSerializer;
import org.bukkit.ChatColor;
import org.bukkit.OfflinePlayer;
import org.bukkit.entity.Entity;
import org.bukkit.scoreboard.Criteria;
import org.bukkit.scoreboard.DisplaySlot;
import org.bukkit.scoreboard.NameTagVisibility;
import org.bukkit.scoreboard.Objective;
import org.bukkit.scoreboard.RenderType;
import org.bukkit.scoreboard.Score;
import org.bukkit.scoreboard.Scoreboard;
import org.bukkit.scoreboard.Team;

public final class Scoreboards {
    private static final LegacyComponentSerializer LEGACY = LegacyComponentSerializer.legacySection();
    private static final Map<String, Criteria> CRITERIA = new LinkedHashMap<>();
    private static Board main;

    private Scoreboards() {
    }

    public static Criteria criteria(String name) {
        return CRITERIA.computeIfAbsent(name, n -> (Criteria) Proxy.newProxyInstance(Scoreboards.class.getClassLoader(), new Class<?>[] {Criteria.class}, (p, m, a) -> switch (m.getName()) {
            case "getName" -> n;
            case "isReadOnly" -> n.equals("health") || n.equals("food") || n.equals("air") || n.equals("armor") || n.equals("level") || n.equals("xp");
            case "getDefaultRenderType" -> n.equals("health") ? RenderType.HEARTS : RenderType.INTEGER;
            case "hashCode" -> n.hashCode();
            case "equals" -> p == a[0];
            case "toString" -> "Criteria{" + n + "}";
            default -> null;
        }));
    }

    public static Manager manager() {
        return new Manager();
    }

    static Board mainBoard() {
        if (main == null) {
            main = new Board(true);
        }
        return main;
    }

    public static final class Manager extends GenScoreboardManager {
        @Override
        public Scoreboard getMainScoreboard() {
            return mainBoard();
        }

        @Override
        public Scoreboard getNewScoreboard() {
            return new Board(false);
        }
    }

    public static final class Board extends GenScoreboard {
        final boolean isMain;
        final Map<String, Obj> objectives = new LinkedHashMap<>();
        final Map<String, Tm> teams = new LinkedHashMap<>();
        final EnumMap<DisplaySlot, Obj> slots = new EnumMap<>(DisplaySlot.class);

        Board(boolean isMain) {
            this.isMain = isMain;
        }

        void op(String name, String... args) {
            if (isMain) {
                Ops.call("scoreboard." + name, args);
            }
        }

        @Override
        public Objective registerNewObjective(String name, String criteria, Component display, RenderType type) {
            return registerNewObjective(name, criteria(criteria), display, type);
        }

        @Override
        public Objective registerNewObjective(String name, Criteria criteria, Component display, RenderType type) {
            if (name.length() > 32767) {
                throw new IllegalArgumentException("The name '" + name + "' is longer than the limit of 32767 characters");
            }
            if (objectives.containsKey(name)) {
                throw new IllegalArgumentException("An objective of name '" + name + "' already exists");
            }
            Obj o = new Obj(this, name, criteria, display == null ? Component.text(name) : display, type == null ? criteria.getDefaultRenderType() : type);
            objectives.put(name, o);
            op("objective.add", name, criteria.getName(), GsonComponentSerializer.gson().serialize(o.display), o.render.name());
            return o;
        }

        @Override
        public Objective registerNewObjective(String name, String criteria, String display, RenderType type) {
            return registerNewObjective(name, criteria(criteria), LEGACY.deserialize(display), type);
        }

        @Override
        public Objective getObjective(String name) {
            return objectives.get(name);
        }

        @Override
        public Set<Objective> getObjectivesByCriteria(String criteria) {
            Set<Objective> out = new LinkedHashSet<>();
            for (Obj o : objectives.values()) {
                if (o.criteria.getName().equals(criteria)) {
                    out.add(o);
                }
            }
            return out;
        }

        @Override
        public Set<Objective> getObjectivesByCriteria(Criteria criteria) {
            return getObjectivesByCriteria(criteria.getName());
        }

        @Override
        public Set<Objective> getObjectives() {
            return new LinkedHashSet<>(objectives.values());
        }

        @Override
        public Objective getObjective(DisplaySlot slot) {
            return slots.get(slot);
        }

        @Override
        public Set<Score> getScores(OfflinePlayer p) {
            return getScores(p.getName());
        }

        @Override
        public Set<Score> getScores(String entry) {
            Set<Score> out = new LinkedHashSet<>();
            for (Obj o : objectives.values()) {
                if (o.scores.containsKey(entry)) {
                    out.add(o.getScore(entry));
                }
            }
            return out;
        }

        @Override
        public Set<Score> getScoresFor(Entity e) {
            return getScores(entryOf(e));
        }

        @Override
        public void resetScores(OfflinePlayer p) {
            resetScores(p.getName());
        }

        @Override
        public void resetScores(String entry) {
            for (Obj o : objectives.values()) {
                o.scores.remove(entry);
            }
            op("score.reset", entry, "");
        }

        @Override
        public void resetScoresFor(Entity e) {
            resetScores(entryOf(e));
        }

        @Override
        public Team getPlayerTeam(OfflinePlayer p) {
            return getEntryTeam(p.getName());
        }

        @Override
        public Team getEntryTeam(String entry) {
            for (Tm t : teams.values()) {
                if (t.entries.contains(entry)) {
                    return t;
                }
            }
            return null;
        }

        @Override
        public Team getEntityTeam(Entity e) {
            return getEntryTeam(entryOf(e));
        }

        @Override
        public Team getTeam(String name) {
            return teams.get(name);
        }

        @Override
        public Set<Team> getTeams() {
            return new LinkedHashSet<>(teams.values());
        }

        @Override
        public Team registerNewTeam(String name) {
            if (teams.containsKey(name)) {
                throw new IllegalArgumentException("Team name '" + name + "' is already in use");
            }
            Tm t = new Tm(this, name);
            teams.put(name, t);
            op("team.add", name);
            return t;
        }

        @Override
        public Set<OfflinePlayer> getPlayers() {
            Set<OfflinePlayer> out = new LinkedHashSet<>();
            for (String e : getEntries()) {
                out.add(org.bukkit.Bukkit.getOfflinePlayer(e));
            }
            return out;
        }

        @Override
        public Set<String> getEntries() {
            Set<String> out = new LinkedHashSet<>();
            for (Obj o : objectives.values()) {
                out.addAll(o.scores.keySet());
            }
            return out;
        }

        @Override
        public void clearSlot(DisplaySlot slot) {
            Obj o = slots.remove(slot);
            if (o != null) {
                o.slot = null;
            }
            op("slot", slot.name(), "");
        }
    }

    static String entryOf(Entity e) {
        return e instanceof org.bukkit.entity.Player p ? p.getName() : e.getUniqueId().toString();
    }

    public static final class Obj extends GenObjective {
        final Board board;
        final String name;
        final Criteria criteria;
        Component display;
        RenderType render;
        DisplaySlot slot;
        boolean registered = true;
        boolean autoUpdate = true;
        NumberFormat format;
        final Map<String, Sc> scores = new LinkedHashMap<>();

        Obj(Board board, String name, Criteria criteria, Component display, RenderType render) {
            this.board = board;
            this.name = name;
            this.criteria = criteria;
            this.display = display;
            this.render = render;
        }

        void check() {
            if (!registered) {
                throw new IllegalStateException("Unregistered scoreboard component");
            }
        }

        @Override
        public String getName() {
            check();
            return name;
        }

        @Override
        public Component displayName() {
            check();
            return display;
        }

        @Override
        public void displayName(Component c) {
            check();
            display = c == null ? Component.empty() : c;
            board.op("objective.display", name, GsonComponentSerializer.gson().serialize(display));
        }

        @Override
        public String getDisplayName() {
            check();
            return LEGACY.serialize(display);
        }

        @Override
        public void setDisplayName(String s) {
            displayName(LEGACY.deserialize(s));
        }

        @Override
        public String getCriteria() {
            check();
            return criteria.getName();
        }

        @Override
        public Criteria getTrackedCriteria() {
            check();
            return criteria;
        }

        @Override
        public boolean isModifiable() {
            check();
            return !criteria.isReadOnly();
        }

        @Override
        public Scoreboard getScoreboard() {
            check();
            return board;
        }

        @Override
        public void unregister() {
            check();
            board.objectives.remove(name);
            if (slot != null) {
                board.slots.remove(slot);
            }
            registered = false;
            board.op("objective.remove", name);
        }

        @Override
        public void setDisplaySlot(DisplaySlot s) {
            check();
            if (slot != null) {
                board.slots.remove(slot);
            }
            slot = s;
            if (s != null) {
                Obj prev = board.slots.put(s, this);
                if (prev != null && prev != this) {
                    prev.slot = null;
                }
                board.op("slot", s.name(), name);
            }
        }

        @Override
        public DisplaySlot getDisplaySlot() {
            check();
            return slot;
        }

        @Override
        public void setRenderType(RenderType t) {
            check();
            render = t;
            board.op("objective.render", name, t.name());
        }

        @Override
        public RenderType getRenderType() {
            check();
            return render;
        }

        @Override
        public Score getScore(OfflinePlayer p) {
            return getScore(p.getName());
        }

        @Override
        public Score getScore(String entry) {
            check();
            return scores.computeIfAbsent(entry, e -> new Sc(this, e));
        }

        @Override
        public Score getScoreFor(Entity e) {
            return getScore(entryOf(e));
        }

        @Override
        public boolean willAutoUpdateDisplay() {
            return autoUpdate;
        }

        @Override
        public void setAutoUpdateDisplay(boolean b) {
            autoUpdate = b;
        }

        @Override
        public NumberFormat numberFormat() {
            return format;
        }

        @Override
        public void numberFormat(NumberFormat f) {
            format = f;
        }
    }

    public static final class Sc extends GenScore {
        final Obj objective;
        final String entry;
        int value;
        boolean set;
        boolean triggerable;
        Component custom;
        NumberFormat format;

        Sc(Obj objective, String entry) {
            this.objective = objective;
            this.entry = entry;
        }

        @Override
        public OfflinePlayer getPlayer() {
            return org.bukkit.Bukkit.getOfflinePlayer(entry);
        }

        @Override
        public String getEntry() {
            return entry;
        }

        @Override
        public Objective getObjective() {
            return objective;
        }

        @Override
        public int getScore() {
            objective.check();
            String r = objective.board.isMain ? Ops.call("scoreboard.score.get", objective.name, entry) : null;
            if (r != null && !r.isEmpty()) {
                try {
                    value = Integer.parseInt(r);
                    set = true;
                } catch (NumberFormatException ignored) {
                }
            }
            return value;
        }

        @Override
        public void setScore(int v) {
            objective.check();
            value = v;
            set = true;
            objective.board.op("score.set", objective.name, entry, Integer.toString(v));
        }

        @Override
        public boolean isScoreSet() {
            objective.check();
            getScore();
            return set;
        }

        @Override
        public Scoreboard getScoreboard() {
            return objective.board;
        }

        @Override
        public void resetScore() {
            objective.check();
            set = false;
            value = 0;
            objective.scores.remove(entry);
            objective.board.op("score.reset", entry, objective.name);
        }

        @Override
        public boolean isTriggerable() {
            return triggerable;
        }

        @Override
        public void setTriggerable(boolean b) {
            triggerable = b;
        }

        @Override
        public Component customName() {
            return custom;
        }

        @Override
        public void customName(Component c) {
            custom = c;
        }

        @Override
        public NumberFormat numberFormat() {
            return format;
        }

        @Override
        public void numberFormat(NumberFormat f) {
            format = f;
        }
    }

    public static final class Tm extends GenTeam {
        final Board board;
        final String name;
        boolean registered = true;
        Component display;
        Component prefix = Component.empty();
        Component suffix = Component.empty();
        NamedTextColor color;
        boolean friendlyFire = true;
        boolean seeInvisible = true;
        final Set<String> entries = new LinkedHashSet<>();
        final EnumMap<Team.Option, Team.OptionStatus> options = new EnumMap<>(Team.Option.class);

        Tm(Board board, String name) {
            this.board = board;
            this.name = name;
            this.display = Component.text(name);
            for (Team.Option o : Team.Option.values()) {
                options.put(o, Team.OptionStatus.ALWAYS);
            }
        }

        void check() {
            if (!registered) {
                throw new IllegalStateException("Unregistered scoreboard component");
            }
        }

        void sync() {
            board.op("team.update", name, GsonComponentSerializer.gson().serialize(display), GsonComponentSerializer.gson().serialize(prefix), GsonComponentSerializer.gson().serialize(suffix), color == null ? "" : color.toString(), Boolean.toString(friendlyFire), Boolean.toString(seeInvisible));
        }

        @Override
        public String getName() {
            check();
            return name;
        }

        @Override
        public Component displayName() {
            check();
            return display;
        }

        @Override
        public void displayName(Component c) {
            check();
            display = c == null ? Component.empty() : c;
            sync();
        }

        @Override
        public Component prefix() {
            check();
            return prefix;
        }

        @Override
        public void prefix(Component c) {
            check();
            prefix = c == null ? Component.empty() : c;
            sync();
        }

        @Override
        public Component suffix() {
            check();
            return suffix;
        }

        @Override
        public void suffix(Component c) {
            check();
            suffix = c == null ? Component.empty() : c;
            sync();
        }

        @Override
        public boolean hasColor() {
            check();
            return color != null;
        }

        @Override
        public TextColor color() {
            check();
            if (color == null) {
                throw new IllegalStateException("Team does not have a color specified");
            }
            return color;
        }

        @Override
        public void color(NamedTextColor c) {
            check();
            color = c;
            sync();
        }

        @Override
        public String getDisplayName() {
            check();
            return LEGACY.serialize(display);
        }

        @Override
        public void setDisplayName(String s) {
            displayName(LEGACY.deserialize(s));
        }

        @Override
        public String getPrefix() {
            check();
            return LEGACY.serialize(prefix);
        }

        @Override
        public void setPrefix(String s) {
            prefix(LEGACY.deserialize(s));
        }

        @Override
        public String getSuffix() {
            check();
            return LEGACY.serialize(suffix);
        }

        @Override
        public void setSuffix(String s) {
            suffix(LEGACY.deserialize(s));
        }

        @Override
        public ChatColor getColor() {
            check();
            if (color == null) {
                return ChatColor.RESET;
            }
            NamedTextColor nearest = NamedTextColor.nearestTo(color);
            String nm = NamedTextColor.NAMES.key(nearest);
            if (nm != null) {
                try {
                    return ChatColor.valueOf(nm.toUpperCase(java.util.Locale.ROOT));
                } catch (IllegalArgumentException ignored) {
                }
            }
            return ChatColor.RESET;
        }

        @Override
        public void setColor(ChatColor c) {
            check();
            if (c == null || !c.isColor()) {
                color = null;
            } else {
                color = NamedTextColor.NAMES.value(c.name().toLowerCase(java.util.Locale.ROOT));
            }
            sync();
        }

        @Override
        public boolean allowFriendlyFire() {
            check();
            return friendlyFire;
        }

        @Override
        public void setAllowFriendlyFire(boolean b) {
            check();
            friendlyFire = b;
            sync();
        }

        @Override
        public boolean canSeeFriendlyInvisibles() {
            check();
            return seeInvisible;
        }

        @Override
        public void setCanSeeFriendlyInvisibles(boolean b) {
            check();
            seeInvisible = b;
            sync();
        }

        @Override
        public NameTagVisibility getNameTagVisibility() {
            check();
            return switch (options.get(Team.Option.NAME_TAG_VISIBILITY)) {
                case ALWAYS -> NameTagVisibility.ALWAYS;
                case NEVER -> NameTagVisibility.NEVER;
                case FOR_OTHER_TEAMS -> NameTagVisibility.HIDE_FOR_OTHER_TEAMS;
                case FOR_OWN_TEAM -> NameTagVisibility.HIDE_FOR_OWN_TEAM;
            };
        }

        @Override
        public void setNameTagVisibility(NameTagVisibility v) {
            setOption(Team.Option.NAME_TAG_VISIBILITY, switch (v) {
                case ALWAYS -> Team.OptionStatus.ALWAYS;
                case NEVER -> Team.OptionStatus.NEVER;
                case HIDE_FOR_OTHER_TEAMS -> Team.OptionStatus.FOR_OTHER_TEAMS;
                case HIDE_FOR_OWN_TEAM -> Team.OptionStatus.FOR_OWN_TEAM;
            });
        }

        @Override
        public Set<OfflinePlayer> getPlayers() {
            check();
            Set<OfflinePlayer> out = new LinkedHashSet<>();
            for (String e : entries) {
                out.add(org.bukkit.Bukkit.getOfflinePlayer(e));
            }
            return out;
        }

        @Override
        public Set<String> getEntries() {
            check();
            return new LinkedHashSet<>(entries);
        }

        @Override
        public int getSize() {
            check();
            return entries.size();
        }

        @Override
        public Scoreboard getScoreboard() {
            check();
            return board;
        }

        @Override
        public void addPlayer(OfflinePlayer p) {
            addEntry(p.getName());
        }

        @Override
        public void addEntry(String entry) {
            check();
            Team old = board.getEntryTeam(entry);
            if (old != null && old != this) {
                old.removeEntry(entry);
            }
            entries.add(entry);
            board.op("team.entry", name, entry, "add");
        }

        @Override
        public void addEntity(Entity e) {
            addEntry(entryOf(e));
        }

        @Override
        public void addEntities(Collection<Entity> es) {
            for (Entity e : es) {
                addEntity(e);
            }
        }

        @Override
        public void addEntries(Collection<String> es) {
            for (String e : es) {
                addEntry(e);
            }
        }

        @Override
        public boolean removePlayer(OfflinePlayer p) {
            return removeEntry(p.getName());
        }

        @Override
        public boolean removeEntry(String entry) {
            check();
            boolean r = entries.remove(entry);
            if (r) {
                board.op("team.entry", name, entry, "remove");
            }
            return r;
        }

        @Override
        public boolean removeEntity(Entity e) {
            return removeEntry(entryOf(e));
        }

        @Override
        public boolean removeEntities(Collection<Entity> es) {
            boolean any = false;
            for (Entity e : es) {
                any |= removeEntity(e);
            }
            return any;
        }

        @Override
        public boolean removeEntries(Collection<String> es) {
            boolean any = false;
            for (String e : es) {
                any |= removeEntry(e);
            }
            return any;
        }

        @Override
        public void unregister() {
            check();
            board.teams.remove(name);
            registered = false;
            board.op("team.remove", name);
        }

        @Override
        public boolean hasPlayer(OfflinePlayer p) {
            return hasEntry(p.getName());
        }

        @Override
        public boolean hasEntry(String entry) {
            check();
            return entries.contains(entry);
        }

        @Override
        public boolean hasEntity(Entity e) {
            return hasEntry(entryOf(e));
        }

        @Override
        public Team.OptionStatus getOption(Team.Option o) {
            check();
            return options.get(o);
        }

        @Override
        public void setOption(Team.Option o, Team.OptionStatus s) {
            check();
            options.put(o, s);
            board.op("team.option", name, o.name(), s.name());
        }

        @Override
        public Iterable<? extends Audience> audiences() {
            List<Audience> out = new ArrayList<>();
            for (String e : entries) {
                org.bukkit.entity.Player p = org.bukkit.Bukkit.getPlayerExact(e);
                if (p != null) {
                    out.add(p);
                }
            }
            return out;
        }
    }

    static String lower(String s) {
        return s.toLowerCase(Locale.ROOT);
    }
}
