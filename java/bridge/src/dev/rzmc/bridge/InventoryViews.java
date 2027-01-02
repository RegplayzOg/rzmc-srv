package dev.rzmc.bridge;

import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.serializer.legacy.LegacyComponentSerializer;
import org.bukkit.entity.HumanEntity;
import org.bukkit.entity.Player;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryView;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.MenuType;

public final class InventoryViews {
    private InventoryViews() {
    }

    public static InventoryView of(Player player) {
        return new View(player, player.getInventory(), Component.translatable("container.crafting"), true);
    }

    public static InventoryView open(Player player, Inventory top, Component title) {
        return new View(player, top, title, false);
    }

    public static final class View implements InventoryView {
        private final Player player;
        private final Inventory top;
        private final Component title;
        private final boolean crafting;
        private Component current;
        private ItemStack cursor;

        View(Player player, Inventory top, Component title, boolean crafting) {
            this.player = player;
            this.top = top;
            this.title = title;
            this.current = title;
            this.crafting = crafting;
        }

        @Override
        public Inventory getTopInventory() {
            return top;
        }

        @Override
        public Inventory getBottomInventory() {
            return player.getInventory();
        }

        @Override
        public HumanEntity getPlayer() {
            return player;
        }

        @Override
        public InventoryType getType() {
            return crafting ? InventoryType.CRAFTING : top.getType();
        }

        @Override
        public void setItem(int slot, ItemStack item) {
            Inventory inv = getInventory(slot);
            if (inv != null) {
                inv.setItem(convertSlot(slot), item);
            }
        }

        @Override
        public ItemStack getItem(int slot) {
            Inventory inv = getInventory(slot);
            return inv == null ? null : inv.getItem(convertSlot(slot));
        }

        @Override
        public void setCursor(ItemStack item) {
            cursor = item;
        }

        @Override
        public ItemStack getCursor() {
            return cursor;
        }

        @Override
        public Inventory getInventory(int rawSlot) {
            if (rawSlot == OUTSIDE) {
                return null;
            }
            if (rawSlot < top.getSize()) {
                return top;
            }
            return player.getInventory();
        }

        @Override
        public int convertSlot(int rawSlot) {
            int n = top.getSize();
            if (rawSlot < n) {
                return rawSlot;
            }
            int slot = rawSlot - n;
            if (slot >= 27) {
                return slot - 27;
            }
            return slot + 9;
        }

        @Override
        public InventoryType.SlotType getSlotType(int slot) {
            if (slot < 0) {
                return InventoryType.SlotType.OUTSIDE;
            }
            if (slot < top.getSize()) {
                return InventoryType.SlotType.CONTAINER;
            }
            int s = slot - top.getSize();
            return s >= 27 ? InventoryType.SlotType.QUICKBAR : InventoryType.SlotType.CONTAINER;
        }

        @Override
        public void open() {
            player.openInventory(this);
        }

        @Override
        public void close() {
            player.closeInventory();
        }

        @Override
        public int countSlots() {
            return top.getSize() + 36;
        }

        @Override
        public boolean setProperty(Property prop, int value) {
            return false;
        }

        @Override
        public Component title() {
            return current;
        }

        @Override
        public String getTitle() {
            return LegacyComponentSerializer.legacySection().serialize(current);
        }

        @Override
        public String getOriginalTitle() {
            return LegacyComponentSerializer.legacySection().serialize(title);
        }

        @Override
        public void setTitle(String t) {
            current = LegacyComponentSerializer.legacySection().deserialize(t);
        }

        @Override
        public MenuType getMenuType() {
            return null;
        }

        @Override
        public String toString() {
            return "RzmcInventoryView{" + player.getName() + "," + getType() + "}";
        }
    }
}
