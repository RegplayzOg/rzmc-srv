package net.minecraft.world.scores;

public abstract class Team {
    public enum Visibility {
        ALWAYS("always"),
        NEVER("never"),
        HIDE_FOR_OTHER_TEAMS("hideForOtherTeams"),
        HIDE_FOR_OWN_TEAM("hideForOwnTeam");

        public final String name;

        Visibility(String name) {
            this.name = name;
        }
    }

    public enum CollisionRule {
        ALWAYS("always"),
        NEVER("never"),
        PUSH_OTHER_TEAMS("pushOtherTeams"),
        PUSH_OWN_TEAM("pushOwnTeam");

        public final String name;

        CollisionRule(String name) {
            this.name = name;
        }
    }
}
