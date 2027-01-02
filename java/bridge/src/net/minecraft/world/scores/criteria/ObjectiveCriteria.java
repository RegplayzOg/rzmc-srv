package net.minecraft.world.scores.criteria;

public class ObjectiveCriteria {
    public static final ObjectiveCriteria DUMMY = new ObjectiveCriteria("dummy");

    private final String name;

    protected ObjectiveCriteria(String name) {
        this.name = name;
    }

    public String getName() {
        return name;
    }

    public enum RenderType {
        INTEGER("integer"),
        HEARTS("hearts");

        public final String id;

        RenderType(String id) {
            this.id = id;
        }
    }
}
