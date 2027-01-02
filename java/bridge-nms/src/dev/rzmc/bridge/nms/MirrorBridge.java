package dev.rzmc.bridge.nms;

import com.google.common.util.concurrent.MoreExecutors;
import dev.rzmc.bridge.net.RzmcNet;
import java.util.concurrent.atomic.AtomicInteger;
import net.minecraft.TracingExecutor;
import net.minecraft.core.BlockPos;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.Pose;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.Level;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;
import org.bukkit.Location;
import org.bukkit.craftbukkit.CraftWorld;
import org.bukkit.craftbukkit.entity.CraftEntity;
import org.bukkit.craftbukkit.entity.CraftHumanEntity;
import org.bukkit.craftbukkit.entity.CraftLivingEntity;
import org.bukkit.craftbukkit.entity.CraftPlayer;

public final class MirrorBridge {
    private static final AtomicInteger FALLBACK_IDS = new AtomicInteger(1 << 30);
    private static volatile boolean nativeIds = true;

    private MirrorBridge() {
    }

    private static native int allocateEntityId();

    public static int nextEntityId() {
        if (nativeIds) {
            try {
                return allocateEntityId();
            } catch (UnsatisfiedLinkError e) {
                nativeIds = false;
            }
        }
        return FALLBACK_IDS.incrementAndGet();
    }

    public static TracingExecutor executor(String name) {
        return new TracingExecutor(MoreExecutors.newDirectExecutorService());
    }

    public static MinecraftServer server() {
        return VanillaBoot.server();
    }

    public static boolean serverRunning(MinecraftServer server) {
        return true;
    }

    public static ServerPlayer player(CraftPlayer player) {
        return RzmcNet.player(player);
    }

    public static ServerPlayer handle(CraftEntity entity) {
        return entity instanceof CraftPlayer player ? RzmcNet.player(player) : null;
    }

    public static CraftEntity bukkitEntity(Entity entity) {
        return RzmcNet.bukkit(entity);
    }

    public static CraftLivingEntity bukkitLiving(LivingEntity entity) {
        return RzmcNet.bukkit(entity);
    }

    public static CraftHumanEntity bukkitHuman(Player player) {
        return RzmcNet.bukkit(player);
    }

    public static CraftPlayer bukkitPlayer(ServerPlayer player) {
        return RzmcNet.bukkit(player);
    }

    public static CraftWorld world(Level level) {
        return null;
    }

    public static Vec3 position(Entity entity) {
        CraftPlayer player = RzmcNet.bukkit(entity);
        if (player == null) {
            return Vec3.ZERO;
        }
        Location location = player.getLocation();
        return new Vec3(location.getX(), location.getY(), location.getZ());
    }

    public static double getX(Entity entity) {
        return position(entity).x;
    }

    public static double getY(Entity entity) {
        return position(entity).y;
    }

    public static double getZ(Entity entity) {
        return position(entity).z;
    }

    public static BlockPos blockPosition(Entity entity) {
        return BlockPos.containing(position(entity));
    }

    public static ChunkPos chunkPosition(Entity entity) {
        BlockPos block = blockPosition(entity);
        return new ChunkPos(block.getX() >> 4, block.getZ() >> 4);
    }

    public static float getYRot(Entity entity) {
        CraftPlayer player = RzmcNet.bukkit(entity);
        return player == null ? 0 : player.getLocation().getYaw();
    }

    public static float getXRot(Entity entity) {
        CraftPlayer player = RzmcNet.bukkit(entity);
        return player == null ? 0 : player.getLocation().getPitch();
    }

    public static float getYHeadRot(Entity entity) {
        return getYRot(entity);
    }

    public static Level level(Entity entity) {
        return null;
    }

    public static ServerLevel serverLevel(ServerPlayer player) {
        return null;
    }

    public static boolean onGround(Entity entity) {
        return false;
    }

    public static Vec3 getDeltaMovement(Entity entity) {
        return Vec3.ZERO;
    }

    public static AABB getBoundingBox(Entity entity) {
        return new AABB(BlockPos.ZERO);
    }

    public static boolean isShiftKeyDown(Entity entity) {
        return false;
    }

    public static boolean isSprinting(Entity entity) {
        return false;
    }

    public static Pose getPose(Entity entity) {
        return Pose.STANDING;
    }

    public static float getHealth(LivingEntity entity) {
        return 20;
    }
}
