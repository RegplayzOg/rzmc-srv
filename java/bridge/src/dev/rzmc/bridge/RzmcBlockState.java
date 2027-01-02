package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenBlockState;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.block.data.BlockData;

public final class RzmcBlockState extends GenBlockState {

    @Override
    protected String rzmcOwner() {
        return "block|" + block.getWorld().getName() + "|" + block.getX() + "|" + block.getY() + "|" + block.getZ();
    }
    private final RzmcBlock block;
    private int state;
    private final int original;

    RzmcBlockState(RzmcBlock block, int state) {
        this.block = block;
        this.state = state;
        this.original = state;
    }

    int stateValue() {
        return state;
    }

    @Override
    public org.bukkit.block.BlockState copy() {
        return TileStates.of(block, state);
    }

    @Override
    public org.bukkit.block.BlockState copy(Location location) {
        RzmcBlock target = new RzmcBlock((RzmcWorld) location.getWorld(), location.getBlockX(), location.getBlockY(), location.getBlockZ());
        return TileStates.of(target, state);
    }

    @Override
    public Block getBlock() {
        if (block == null) {
            throw new IllegalStateException("The blockstate is not placed in the world");
        }
        return block;
    }

    @Override
    public Material getType() {
        return Materials.fromState(state);
    }

    @Override
    public BlockData getBlockData() {
        return BlockDataProxy.fromState(state);
    }

    @Override
    public void setBlockData(BlockData data) {
        state = BlockDataProxy.stateOf(data);
    }

    @Override
    public void setType(Material type) {
        state = Natives.defaultState(Materials.toKey(type));
    }

    @Override
    public int getX() {
        return block == null ? 0 : block.getX();
    }

    @Override
    public int getY() {
        return block == null ? 0 : block.getY();
    }

    @Override
    public int getZ() {
        return block == null ? 0 : block.getZ();
    }

    @Override
    public World getWorld() {
        return block == null ? null : block.getWorld();
    }

    @Override
    public Location getLocation() {
        return block == null ? null : block.getLocation();
    }

    @Override
    public boolean isPlaced() {
        return block != null;
    }

    @Override
    public boolean update() {
        return update(false, true);
    }

    @Override
    public boolean update(boolean force) {
        return update(force, true);
    }

    @Override
    public boolean update(boolean force, boolean applyPhysics) {
        if (block == null) {
            return false;
        }
        if (!force && block.state() != original) {
            return false;
        }
        return Natives.setBlockState(block.getWorld().getName(), block.getX(), block.getY(), block.getZ(), state);
    }

    @Override
    public org.bukkit.material.MaterialData getData() {
        return World36.materialData(getBlockData());
    }

    @Override
    public byte getRawData() {
        return World36.rawData(getBlockData());
    }

    @Override
    public void setData(org.bukkit.material.MaterialData data) {
        if (data == null) {
            throw new IllegalArgumentException("data");
        }
        setBlockData(World36.fromMaterialData(data));
    }

    @Override
    public void setRawData(byte data) {
        setBlockData(World36.withRaw(getBlockData(), data & 0xFF));
    }
}
