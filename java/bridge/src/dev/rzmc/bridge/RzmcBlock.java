package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenBlock;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.block.BlockFace;
import org.bukkit.block.BlockState;
import org.bukkit.block.data.BlockData;

public final class RzmcBlock extends GenBlock {

    @Override
    protected String rzmcOwner() {
        return "block|" + world.getName() + "|" + x + "|" + y + "|" + z;
    }
    private final RzmcWorld world;
    private final int x;
    private final int y;
    private final int z;

    RzmcBlock(RzmcWorld world, int x, int y, int z) {
        this.world = world;
        this.x = x;
        this.y = y;
        this.z = z;
    }

    int state() {
        return Natives.blockState(world.getName(), x, y, z);
    }

    @Override
    public Material getType() {
        return Materials.fromState(state());
    }

    @Override
    public BlockData getBlockData() {
        return BlockDataProxy.fromState(state());
    }

    @Override
    public void setType(Material type) {
        setType(type, true);
    }

    @Override
    public void setType(Material type, boolean applyPhysics) {
        world.setType(x, y, z, type);
    }

    @Override
    public void setBlockData(BlockData data) {
        setBlockData(data, true);
    }

    @Override
    public void setBlockData(BlockData data, boolean applyPhysics) {
        world.setBlockData(x, y, z, data);
    }

    @Override
    public int getX() {
        return x;
    }

    @Override
    public int getY() {
        return y;
    }

    @Override
    public int getZ() {
        return z;
    }

    @Override
    public World getWorld() {
        return world;
    }

    @Override
    public Location getLocation() {
        return new Location(world, x, y, z);
    }

    @Override
    public Location getLocation(Location loc) {
        if (loc != null) {
            loc.setWorld(world);
            loc.setX(x);
            loc.setY(y);
            loc.setZ(z);
            loc.setYaw(0);
            loc.setPitch(0);
        }
        return loc;
    }

    @Override
    public BlockState getState() {
        return TileStates.of(this, state());
    }

    @Override
    public org.bukkit.Chunk getChunk() {
        return new RzmcChunk(world, x >> 4, z >> 4);
    }

    @Override
    public BlockState getState(boolean useSnapshot) {
        return getState();
    }

    @Override
    public Block getRelative(int dx, int dy, int dz) {
        return new RzmcBlock(world, x + dx, y + dy, z + dz);
    }

    @Override
    public Block getRelative(BlockFace face) {
        return getRelative(face, 1);
    }

    @Override
    public Block getRelative(BlockFace face, int distance) {
        return getRelative(face.getModX() * distance, face.getModY() * distance, face.getModZ() * distance);
    }

    @Override
    public boolean isEmpty() {
        return getType().isAir();
    }

    @Override
    public boolean isLiquid() {
        Material m = getType();
        return m == Material.WATER || m == Material.LAVA;
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof RzmcBlock b && b.x == x && b.y == y && b.z == z && b.world.equals(world);
    }

    @Override
    public int hashCode() {
        return (y << 24) ^ x ^ z ^ world.hashCode();
    }

    @Override
    public String toString() {
        return "CraftBlock{pos=BlockPos{x=" + x + ", y=" + y + ", z=" + z + "},type=" + getType() + ",data=" + getBlockData() + ",fluid=}";
    }

    @Override
    public void setMetadata(String key, org.bukkit.metadata.MetadataValue value) {
        Extras.setMetadata(rzmcOwner(), key, value);
    }

    @Override
    public java.util.List<org.bukkit.metadata.MetadataValue> getMetadata(String key) {
        return Extras.getMetadata(rzmcOwner(), key);
    }

    @Override
    public boolean hasMetadata(String key) {
        return Extras.hasMetadata(rzmcOwner(), key);
    }

    @Override
    public void removeMetadata(String key, org.bukkit.plugin.Plugin plugin) {
        Extras.removeMetadata(rzmcOwner(), key, plugin);
    }

    @Override
    public boolean canPlace(BlockData data) {
        return World36.canPlace(this, data);
    }

    @Override
    public org.bukkit.SoundGroup getBlockSoundGroup() {
        return World36.soundGroup(this);
    }

    @Override
    public byte getData() {
        return World36.rawData(getBlockData());
    }
}
