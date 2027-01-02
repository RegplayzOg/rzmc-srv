package net.minecraft.network.protocol.game;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import dev.rzmc.bridge.Ops;
import java.util.Collection;
import java.util.List;
import java.util.Optional;
import java.util.UUID;
import net.minecraft.network.chat.Component;
import net.minecraft.network.protocol.Packet;
import net.minecraft.world.scores.PlayerTeam;
import net.minecraft.world.scores.Team;
import net.minecraft.world.scores.TeamColor;

public class ClientboundSetPlayerTeamPacket implements Packet<Object> {
    public enum Action {
        ADD,
        REMOVE
    }

    public record Parameters(Component displayName, int options, Team.Visibility nametagVisibility, Team.CollisionRule collisionRule, Optional<TeamColor> color, Component playerPrefix, Component playerSuffix) {
        Parameters(PlayerTeam team) {
            this(team.getDisplayName(), team.packOptions(), team.getNameTagVisibility(), team.getCollisionRule(), team.getColor(), team.getPlayerPrefix(), team.getPlayerSuffix());
        }
    }

    private final String name;
    private final int method;
    private final Optional<Parameters> parameters;
    private final Collection<String> players;

    private ClientboundSetPlayerTeamPacket(String name, int method, Optional<Parameters> parameters, Collection<String> players) {
        this.name = name;
        this.method = method;
        this.parameters = parameters;
        this.players = players;
    }

    public static ClientboundSetPlayerTeamPacket createAddOrModifyPacket(PlayerTeam team, boolean add) {
        return new ClientboundSetPlayerTeamPacket(team.getName(), add ? 0 : 2, Optional.of(new Parameters(team)), add ? List.copyOf(team.getPlayers()) : List.of());
    }

    public static ClientboundSetPlayerTeamPacket createRemovePacket(PlayerTeam team) {
        return new ClientboundSetPlayerTeamPacket(team.getName(), 1, Optional.empty(), List.of());
    }

    public static ClientboundSetPlayerTeamPacket createPlayerPacket(PlayerTeam team, String player, Action action) {
        return new ClientboundSetPlayerTeamPacket(team.getName(), action == Action.ADD ? 3 : 4, Optional.empty(), List.of(player));
    }

    public String getName() {
        return name;
    }

    public Collection<String> getPlayers() {
        return players;
    }

    public Optional<Parameters> getParameters() {
        return parameters;
    }

    public Action getTeamAction() {
        return method == 0 ? Action.ADD : method == 1 ? Action.REMOVE : null;
    }

    public Action getPlayerAction() {
        return method == 3 ? Action.ADD : method == 4 ? Action.REMOVE : null;
    }

    @Override
    public void rzmcSend(UUID viewer) {
        JsonObject o = new JsonObject();
        o.addProperty("name", name);
        o.addProperty("method", method);
        if (parameters.isPresent()) {
            Parameters p = parameters.get();
            o.addProperty("display", p.displayName().rzmcJson());
            o.addProperty("flags", p.options());
            o.addProperty("visibility", p.nametagVisibility().name);
            o.addProperty("collision", p.collisionRule().name);
            o.addProperty("color", p.color().map(Enum::ordinal).orElse(21));
            o.addProperty("prefix", p.playerPrefix().rzmcJson());
            o.addProperty("suffix", p.playerSuffix().rzmcJson());
        }
        JsonArray list = new JsonArray();
        for (String s : players) {
            list.add(s);
        }
        o.add("players", list);
        dev.rzmc.bridge.NmsBridge.emit("nms.team", viewer.toString(), o.toString());
    }
}
