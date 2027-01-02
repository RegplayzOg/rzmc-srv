package net.minecraft.world.scores;

import java.util.ArrayList;
import java.util.Collection;
import java.util.Optional;
import net.minecraft.network.chat.Component;

public class PlayerTeam extends Team {
    private final String name;
    private final Collection<String> players = new ArrayList<>();
    private Component displayName;
    private Component prefix = Component.literal("");
    private Component suffix = Component.literal("");
    private boolean friendlyFire = true;
    private boolean seeFriendlyInvisibles = true;
    private Visibility visibility = Visibility.ALWAYS;
    private CollisionRule collisionRule = CollisionRule.ALWAYS;
    private Optional<TeamColor> color = Optional.empty();

    public PlayerTeam(Scoreboard scoreboard, String name) {
        this.name = name;
        this.displayName = Component.literal(name);
    }

    public String getName() {
        return name;
    }

    public Collection<String> getPlayers() {
        return players;
    }

    public Component getDisplayName() {
        return displayName;
    }

    public void setDisplayName(Component displayName) {
        this.displayName = displayName;
    }

    public Component getPlayerPrefix() {
        return prefix;
    }

    public void setPlayerPrefix(Component prefix) {
        this.prefix = prefix;
    }

    public Component getPlayerSuffix() {
        return suffix;
    }

    public void setPlayerSuffix(Component suffix) {
        this.suffix = suffix;
    }

    public void setAllowFriendlyFire(boolean v) {
        this.friendlyFire = v;
    }

    public void setSeeFriendlyInvisibles(boolean v) {
        this.seeFriendlyInvisibles = v;
    }

    public void setNameTagVisibility(Visibility v) {
        this.visibility = v;
    }

    public Visibility getNameTagVisibility() {
        return visibility;
    }

    public void setCollisionRule(CollisionRule r) {
        this.collisionRule = r;
    }

    public CollisionRule getCollisionRule() {
        return collisionRule;
    }

    public void setColor(Optional<TeamColor> color) {
        this.color = color;
    }

    public Optional<TeamColor> getColor() {
        return color;
    }

    public int packOptions() {
        int flags = 0;
        if (friendlyFire) {
            flags |= 1;
        }
        if (seeFriendlyInvisibles) {
            flags |= 2;
        }
        return flags;
    }
}
