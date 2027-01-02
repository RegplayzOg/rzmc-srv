package dev.rzmc.shim.worldedit;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.bukkit.adapter.BukkitImplAdapter;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.internal.wna.WorldNativeAccess;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.registry.state.BooleanProperty;
import com.sk89q.worldedit.registry.state.DirectionalProperty;
import com.sk89q.worldedit.registry.state.EnumProperty;
import com.sk89q.worldedit.registry.state.IntegerProperty;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.DataFixer;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.entity.EntityType;
import com.sk89q.worldedit.world.entity.EntityTypes;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.item.ItemTypes;
import com.sk89q.worldedit.world.registry.BlockMaterial;
import dev.rzmc.bridge.Natives;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.OptionalInt;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.World;
import org.bukkit.entity.Entity;
import org.bukkit.entity.Player;
import org.bukkit.inventory.ItemStack;
import org.enginehub.linbus.tree.LinCompoundTag;

public final class RzmcWeAdapter implements BukkitImplAdapter {
    private static final Map<Integer, BlockState> FROM_NATIVE = new ConcurrentHashMap<>();
    private static final Map<BlockState, Integer> TO_NATIVE = new ConcurrentHashMap<>();
    private static final Map<String, Map<String, Property<?>>> PROPERTIES = new ConcurrentHashMap<>();

    private static final DataFixer DATA_FIXER = new DataFixer() {
        @Override
        public <T> T fixUp(FixType<T> type, T original, int srcVer) {
            return original;
        }
    };

    public RzmcWeAdapter() {
    }

    static int nativeId(BlockState state) {
        Integer cached = TO_NATIVE.get(state);
        if (cached != null) {
            return cached;
        }
        int id = Natives.stateFromName(state.getAsString());
        if (id < 0) {
            id = Natives.defaultState(state.getBlockType().id());
        }
        if (id < 0) {
            id = 0;
        }
        TO_NATIVE.put(state, id);
        return id;
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    static BlockState fromNativeId(int id) {
        BlockState cached = FROM_NATIVE.get(id);
        if (cached != null) {
            return cached;
        }
        String name = Natives.stateName(id);
        String base = name;
        String props = "";
        int br = name.indexOf('[');
        if (br >= 0) {
            base = name.substring(0, br);
            props = name.substring(br + 1, name.lastIndexOf(']'));
        }
        BlockType type = BlockTypes.get(base);
        BlockState state;
        if (type == null) {
            state = BlockTypes.AIR.getDefaultState();
        } else {
            state = type.getDefaultState();
            if (!props.isEmpty()) {
                for (String kv : props.split(",")) {
                    int eq = kv.indexOf('=');
                    Property p = type.getProperty(kv.substring(0, eq));
                    if (p != null) {
                        state = (BlockState) state.with(p, p.getValueFor(kv.substring(eq + 1)));
                    }
                }
            }
        }
        FROM_NATIVE.put(id, state);
        return state;
    }

    @Override
    public DataFixer getDataFixer() {
        return DATA_FIXER;
    }

    @Override
    public BlockState getBlock(Location location) {
        return fromNativeId(Natives.blockState(location.getWorld().getName(), location.getBlockX(), location.getBlockY(), location.getBlockZ()));
    }

    @Override
    public BaseBlock getFullBlock(Location location) {
        return getBlock(location).toBaseBlock();
    }

    @Override
    public WorldNativeAccess<?, ?, ?> createWorldNativeAccess(World world) {
        return new RzmcNativeAccess(world.getName());
    }

    @Override
    public BaseEntity getEntity(Entity entity) {
        EntityType type = EntityTypes.get(entity.getType().getKey().toString());
        return new BaseEntity(type);
    }

    @Override
    public Entity createEntity(Location location, BaseEntity state) {
        org.bukkit.entity.EntityType type = org.bukkit.Registry.ENTITY_TYPE.get(org.bukkit.NamespacedKey.fromString(state.getType().id()));
        if (type == null) {
            return null;
        }
        return location.getWorld().spawnEntity(location, type);
    }

    @Override
    public Component getRichBlockName(BlockType blockType) {
        return TranslatableComponent.of(translationKey("block", blockType.id()));
    }

    @Override
    public Component getRichItemName(ItemType itemType) {
        return TranslatableComponent.of(translationKey("item", itemType.id()));
    }

    @Override
    public Component getRichItemName(BaseItemStack itemStack) {
        return TranslatableComponent.of(translationKey("item", itemStack.getType().id()));
    }

    private static String translationKey(String kind, String id) {
        int colon = id.indexOf(':');
        String ns = colon < 0 ? "minecraft" : id.substring(0, colon);
        String path = colon < 0 ? id : id.substring(colon + 1);
        return kind + "." + ns + "." + path.replace('/', '.');
    }

    @Override
    public BlockMaterial getBlockMaterial(BlockType blockType) {
        return null;
    }

    @Override
    @SuppressWarnings({"unchecked", "rawtypes"})
    public Map<String, ? extends Property<?>> getProperties(BlockType blockType) {
        return PROPERTIES.computeIfAbsent(blockType.id(), id -> {
            int def = Natives.defaultState(id);
            Map<String, Property<?>> out = new LinkedHashMap<>();
            if (def < 0) {
                return out;
            }
            int lo = def;
            while (lo > 0 && sameBlock(lo - 1, id)) {
                lo--;
            }
            Map<String, LinkedHashSet<String>> values = new LinkedHashMap<>();
            for (int s = lo; sameBlock(s, id); s++) {
                String name = Natives.stateName(s);
                int br = name.indexOf('[');
                if (br < 0) {
                    break;
                }
                for (String kv : name.substring(br + 1, name.lastIndexOf(']')).split(",")) {
                    int eq = kv.indexOf('=');
                    values.computeIfAbsent(kv.substring(0, eq), k -> new LinkedHashSet<>()).add(kv.substring(eq + 1));
                }
            }
            for (Map.Entry<String, LinkedHashSet<String>> e : values.entrySet()) {
                out.put(e.getKey(), createProperty(e.getKey(), new ArrayList<>(e.getValue())));
            }
            return out;
        });
    }

    private static boolean sameBlock(int state, String id) {
        String name = Natives.stateName(state);
        int br = name.indexOf('[');
        return (br < 0 ? name : name.substring(0, br)).equals(id);
    }

    private static Property<?> createProperty(String name, List<String> values) {
        boolean bool = true;
        boolean integer = true;
        boolean direction = name.equals("facing");
        for (String v : values) {
            if (!v.equals("true") && !v.equals("false")) {
                bool = false;
            }
            try {
                Integer.parseInt(v);
            } catch (NumberFormatException e) {
                integer = false;
            }
            switch (v) {
                case "north", "south", "east", "west", "up", "down" -> {
                }
                default -> direction = false;
            }
        }
        if (bool) {
            List<Boolean> list = new ArrayList<>();
            for (String v : values) {
                list.add(Boolean.parseBoolean(v));
            }
            return new BooleanProperty(name, list);
        }
        if (integer) {
            List<Integer> list = new ArrayList<>();
            for (String v : values) {
                list.add(Integer.parseInt(v));
            }
            return new IntegerProperty(name, list);
        }
        if (direction) {
            List<Direction> list = new ArrayList<>();
            for (String v : values) {
                list.add(Direction.valueOf(v.toUpperCase(Locale.ROOT)));
            }
            return new DirectionalProperty(name, list);
        }
        return new EnumProperty(name, values);
    }

    @Override
    public void sendFakeNBT(Player player, BlockVector3 pos, LinCompoundTag nbtData) {
    }

    @Override
    public void sendFakeOP(Player player) {
    }

    @Override
    public boolean canPlaceAt(World world, BlockVector3 position, BlockState blockState) {
        return true;
    }

    @Override
    public ItemStack adapt(BaseItemStack item) {
        Material material = Material.matchMaterial(item.getType().id());
        if (material == null) {
            material = Material.AIR;
        }
        return new ItemStack(material, item.getAmount());
    }

    @Override
    public BaseItemStack adapt(ItemStack itemStack) {
        ItemType type = ItemTypes.get(itemStack.getType().getKey().toString());
        if (type == null) {
            type = ItemTypes.AIR;
        }
        return new BaseItemStack(type, itemStack.getAmount());
    }

    @Override
    public Set<SideEffect> getSupportedSideEffects() {
        return Set.of(SideEffect.LIGHTING, SideEffect.NEIGHBORS, SideEffect.UPDATE, SideEffect.NETWORK);
    }

    @Override
    public OptionalInt getInternalBlockStateId(BlockState state) {
        return OptionalInt.of(nativeId(state));
    }

    @Override
    public OptionalInt getInternalBlockStateId(org.bukkit.block.data.BlockData data) {
        int id = Natives.stateFromName(data.getAsString());
        return id < 0 ? OptionalInt.empty() : OptionalInt.of(id);
    }

    @Override
    public boolean clearContainerBlockContents(World world, BlockVector3 pt) {
        return false;
    }

    private static final class RzmcNativeAccess implements WorldNativeAccess<Long, Integer, BlockVector3> {
        private final String world;

        RzmcNativeAccess(String world) {
            this.world = world;
        }

        @Override
        public Long getChunk(int chunkX, int chunkZ) {
            return ((long) chunkX << 32) | (chunkZ & 0xFFFFFFFFL);
        }

        @Override
        public Integer toNative(BlockState state) {
            return nativeId(state);
        }

        @Override
        public Integer getBlockState(Long chunk, BlockVector3 position) {
            return Natives.blockState(world, position.x(), position.y(), position.z());
        }

        @Override
        public Integer setBlockState(Long chunk, BlockVector3 position, Integer state) {
            int old = Natives.blockState(world, position.x(), position.y(), position.z());
            if (old != state) {
                Natives.setBlockState(world, position.x(), position.y(), position.z(), state);
            }
            return old;
        }

        @Override
        public Integer getValidBlockForPosition(Integer block, BlockVector3 position) {
            return block;
        }

        @Override
        public BlockVector3 getPosition(int x, int y, int z) {
            return BlockVector3.at(x, y, z);
        }

        @Override
        public void updateLightingForBlock(BlockVector3 position) {
        }

        @Override
        public boolean updateTileEntity(BlockVector3 position, LinCompoundTag tag) {
            return false;
        }

        @Override
        public void notifyBlockUpdate(Long chunk, BlockVector3 position, Integer oldState, Integer newState) {
        }

        @Override
        public boolean isChunkTicking(Long chunk) {
            return true;
        }

        @Override
        public void markBlockChanged(Long chunk, BlockVector3 position) {
        }

        @Override
        public void notifyNeighbors(BlockVector3 pos, Integer oldState, Integer newState) {
        }

        @Override
        public void updateNeighbors(BlockVector3 pos, Integer oldState, Integer newState, int recursionLimit) {
        }

        @Override
        public void onBlockStateChange(BlockVector3 pos, Integer oldState, Integer newState) {
        }
    }
}
