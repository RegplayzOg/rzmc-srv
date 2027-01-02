package dev.rz.testplugin;

import io.papermc.paper.event.player.AsyncChatEvent;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer;
import org.bukkit.Bukkit;
import org.bukkit.Material;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.plugin.java.JavaPlugin;

public final class RzTest extends JavaPlugin implements Listener {
    private int ticks;

    @Override
    public void onEnable() {
        getLogger().info("RzTest enabled");
        getServer().getPluginManager().registerEvents(this, this);
        Bukkit.getScheduler().runTaskTimer(this, () -> ticks++, 1L, 1L);
    }

    @Override
    public void onDisable() {
        getLogger().info("RzTest disabled after " + ticks + " ticks");
    }

    @EventHandler
    public void onJoin(PlayerJoinEvent e) {
        e.getPlayer().sendMessage(Component.text("Welcome, " + e.getPlayer().getName() + "! (RzTest)"));
        getLogger().info("join: " + e.getPlayer().getName());
    }

    @EventHandler
    public void onQuit(PlayerQuitEvent e) {
        getLogger().info("quit: " + e.getPlayer().getName());
    }

    @EventHandler
    public void onBreak(BlockBreakEvent e) {
        getLogger().info("break: " + e.getBlock().getType() + " by " + e.getPlayer().getName());
        if (e.getBlock().getType() == Material.BEDROCK) {
            e.setCancelled(true);
            e.getPlayer().sendMessage(Component.text("Bedrock is protected (RzTest)"));
        }
    }

    @EventHandler
    public void onChat(AsyncChatEvent e) {
        String text = PlainTextComponentSerializer.plainText().serialize(e.message());
        getLogger().info("chat: " + text);
        if (text.contains("blockme")) {
            e.setCancelled(true);
        }
    }

    @Override
    public boolean onCommand(CommandSender sender, Command command, String label, String[] args) {
        if (command.getName().equalsIgnoreCase("hello")) {
            sender.sendMessage(Component.text("Hello from RzTest, " + sender.getName() + "!"));
            return true;
        }
        if (command.getName().equalsIgnoreCase("tickcount")) {
            sender.sendMessage(Component.text("RzTest ticks=" + ticks));
            return true;
        }
        if (command.getName().equalsIgnoreCase("m3")) {
            org.bukkit.NamespacedKey key = new org.bukkit.NamespacedKey(this, "rz_emerald");
            Bukkit.removeRecipe(key);
            org.bukkit.inventory.ShapedRecipe r = new org.bukkit.inventory.ShapedRecipe(key, new org.bukkit.inventory.ItemStack(Material.EMERALD, 3));
            r.shape("DD", "DD");
            r.setIngredient('D', Material.DIAMOND);
            boolean added = Bukkit.addRecipe(r);
            sender.sendMessage(Component.text("recipe added=" + added + " has=" + (Bukkit.getRecipe(key) != null)));
            if (sender instanceof org.bukkit.entity.Player p) {
                org.bukkit.scoreboard.Scoreboard sb = Bukkit.getScoreboardManager().getMainScoreboard();
                org.bukkit.scoreboard.Team t = sb.getTeam("rzteam");
                if (t == null) {
                    t = sb.registerNewTeam("rzteam");
                }
                t.prefix(Component.text("[RZ] ", net.kyori.adventure.text.format.NamedTextColor.GOLD));
                t.addEntry(p.getName());
                p.displayName(Component.text("Shiny" + p.getName()));
                p.playerListName(Component.text("TAB-" + p.getName()));
                sender.sendMessage(Component.text("team=" + t.getName() + " size=" + t.getSize() + " display=" + p.getDisplayName() + " addr=" + p.getAddress()));
                sender.sendMessage(Component.text("border=" + p.getWorld().getWorldBorder().getSize() + " pvp=" + p.getWorld().getPVP() + " ticksPlayed=" + p.getStatistic(org.bukkit.Statistic.JUMP)));
                org.bukkit.util.RayTraceResult rr = p.getWorld().rayTraceBlocks(p.getEyeLocation(), new org.bukkit.util.Vector(0, -1, 0), 10);
                sender.sendMessage(Component.text("ray=" + (rr == null ? "none" : rr.getHitBlock().getType() + "@" + rr.getHitBlockFace())));
            }
            return true;
        }
        return false;
    }
}
