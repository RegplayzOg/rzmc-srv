package net.minecraft.world.scores;

import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.numbers.NumberFormat;
import net.minecraft.world.scores.criteria.ObjectiveCriteria;

public class Objective {
    private final String name;
    private final ObjectiveCriteria criteria;
    private final boolean displayAutoUpdate;
    private final NumberFormat numberFormat;
    private Component displayName;
    private ObjectiveCriteria.RenderType renderType;

    public Objective(Scoreboard scoreboard, String name, ObjectiveCriteria criteria, Component displayName, ObjectiveCriteria.RenderType renderType, boolean displayAutoUpdate, NumberFormat numberFormat) {
        this.name = name;
        this.criteria = criteria;
        this.displayName = displayName;
        this.renderType = renderType;
        this.displayAutoUpdate = displayAutoUpdate;
        this.numberFormat = numberFormat;
    }

    public String getName() {
        return name;
    }

    public Component getDisplayName() {
        return displayName;
    }

    public void setDisplayName(Component displayName) {
        this.displayName = displayName;
    }

    public ObjectiveCriteria.RenderType getRenderType() {
        return renderType;
    }

    public void setRenderType(ObjectiveCriteria.RenderType renderType) {
        this.renderType = renderType;
    }

    public ObjectiveCriteria getCriteria() {
        return criteria;
    }

    public boolean displayAutoUpdate() {
        return displayAutoUpdate;
    }

    public NumberFormat numberFormat() {
        return numberFormat;
    }
}
