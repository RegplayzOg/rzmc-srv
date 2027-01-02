package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenPlayerInventory;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.ListIterator;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.entity.HumanEntity;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.inventory.EquipmentSlot;
import org.bukkit.inventory.InventoryHolder;
import org.bukkit.inventory.ItemStack;

public final class RzmcPlayerInventory extends GenPlayerInventory {
    private final RzmcPlayer player;
    private int maxStack = 64;

    RzmcPlayerInventory(RzmcPlayer player) {
        this.player = player;
    }

    @Override
    protected String rzmcOwner() {
        return "inventory|player|" + player.getUniqueId();
    }

    @Override
    public int getSize() {
        return 41;
    }

    @Override
    public int getMaxStackSize() {
        return maxStack;
    }

    @Override
    public void setMaxStackSize(int size) {
        maxStack = size;
    }

    @Override
    public ItemStack getItem(int slot) {
        String json = Ops.call("player.item.get", player.getUniqueId().toString(), Integer.toString(slot));
        if (json != null) {
            return json.isEmpty() ? null : ItemCodec.fromJson(json);
        }
        String id = Natives.playerItemId(player.hi(), player.lo(), slot);
        if (id == null || id.isEmpty() || id.equals("minecraft:air")) {
            return null;
        }
        return new RzmcItemStack(Materials.fromKey(id), Natives.playerItemCount(player.hi(), player.lo(), slot));
    }

    @Override
    public void setItem(int slot, ItemStack item) {
        boolean empty = item == null || item.getType() == Material.AIR || item.getAmount() <= 0;
        String r = Ops.call("player.item.set", player.getUniqueId().toString(), Integer.toString(slot), empty ? "" : ItemCodec.itemJson(item));
        if (r == null) {
            if (empty) {
                Natives.playerSetItem(player.hi(), player.lo(), slot, "minecraft:air", 0);
            } else {
                Natives.playerSetItem(player.hi(), player.lo(), slot, Materials.toKey(item.getType()), item.getAmount());
            }
        }
    }

    @Override
    public void setItem(EquipmentSlot slot, ItemStack item) {
        setItem(slotIndex(slot), item);
    }

    @Override
    public ItemStack getItem(EquipmentSlot slot) {
        ItemStack s = getItem(slotIndex(slot));
        return s == null ? new ItemStack(Material.AIR) : s;
    }

    private int slotIndex(EquipmentSlot slot) {
        return switch (slot) {
            case HAND -> getHeldItemSlot();
            case OFF_HAND -> 40;
            case FEET -> 36;
            case LEGS -> 37;
            case CHEST -> 38;
            case HEAD -> 39;
            default -> throw new IllegalArgumentException("Not a player slot: " + slot);
        };
    }

    @Override
    public ItemStack[] getContents() {
        ItemStack[] out = new ItemStack[getSize()];
        for (int i = 0; i < out.length; i++) {
            out[i] = getItem(i);
        }
        return out;
    }

    @Override
    public void setContents(ItemStack[] items) {
        for (int i = 0; i < getSize(); i++) {
            setItem(i, i < items.length ? items[i] : null);
        }
    }

    @Override
    public ItemStack[] getStorageContents() {
        ItemStack[] out = new ItemStack[36];
        for (int i = 0; i < 36; i++) {
            out[i] = getItem(i);
        }
        return out;
    }

    @Override
    public void setStorageContents(ItemStack[] items) {
        for (int i = 0; i < 36; i++) {
            setItem(i, i < items.length ? items[i] : null);
        }
    }

    @Override
    public ItemStack[] getArmorContents() {
        return new ItemStack[] {getItem(36), getItem(37), getItem(38), getItem(39)};
    }

    @Override
    public void setArmorContents(ItemStack[] items) {
        for (int i = 0; i < 4; i++) {
            setItem(36 + i, i < items.length ? items[i] : null);
        }
    }

    @Override
    public ItemStack[] getExtraContents() {
        return new ItemStack[] {getItem(40)};
    }

    @Override
    public void setExtraContents(ItemStack[] items) {
        setItem(40, items.length > 0 ? items[0] : null);
    }

    @Override
    public ItemStack getHelmet() {
        return getItem(39);
    }

    @Override
    public ItemStack getChestplate() {
        return getItem(38);
    }

    @Override
    public ItemStack getLeggings() {
        return getItem(37);
    }

    @Override
    public ItemStack getBoots() {
        return getItem(36);
    }

    @Override
    public void setHelmet(ItemStack item) {
        setItem(39, item);
    }

    @Override
    public void setChestplate(ItemStack item) {
        setItem(38, item);
    }

    @Override
    public void setLeggings(ItemStack item) {
        setItem(37, item);
    }

    @Override
    public void setBoots(ItemStack item) {
        setItem(36, item);
    }

    @Override
    public ItemStack getItemInMainHand() {
        ItemStack s = getItem(getHeldItemSlot());
        return s == null ? new ItemStack(Material.AIR) : s;
    }

    @Override
    public void setItemInMainHand(ItemStack item) {
        setItem(getHeldItemSlot(), item);
    }

    @Override
    public ItemStack getItemInOffHand() {
        ItemStack s = getItem(40);
        return s == null ? new ItemStack(Material.AIR) : s;
    }

    @Override
    public void setItemInOffHand(ItemStack item) {
        setItem(40, item);
    }

    @Override
    public ItemStack getItemInHand() {
        return getItemInMainHand();
    }

    @Override
    public void setItemInHand(ItemStack item) {
        setItemInMainHand(item);
    }

    @Override
    public int getHeldItemSlot() {
        return Natives.playerHeldSlot(player.hi(), player.lo());
    }

    @Override
    public void setHeldItemSlot(int slot) {
        if (slot < 0 || slot > 8) {
            throw new IllegalArgumentException("Slot is not between 0 and 8 inclusive");
        }
        Natives.playerSetHeldSlot(player.hi(), player.lo(), slot);
    }

    @Override
    public HashMap<Integer, ItemStack> addItem(ItemStack... items) {
        return InvAlgo.add(this, items);
    }

    @Override
    public HashMap<Integer, ItemStack> removeItem(ItemStack... items) {
        return InvAlgo.remove(this, items, true);
    }

    @Override
    public HashMap<Integer, ItemStack> removeItemAnySlot(ItemStack... items) {
        return InvAlgo.remove(this, items, false);
    }

    @Override
    public boolean contains(Material m) {
        return InvAlgo.contains(this, m);
    }

    @Override
    public boolean contains(ItemStack s) {
        return InvAlgo.contains(this, s);
    }

    @Override
    public boolean contains(Material m, int amount) {
        return InvAlgo.contains(this, m, amount);
    }

    @Override
    public boolean contains(ItemStack s, int amount) {
        return InvAlgo.contains(this, s, amount);
    }

    @Override
    public boolean containsAtLeast(ItemStack s, int amount) {
        return InvAlgo.containsAtLeast(this, s, amount);
    }

    @Override
    public HashMap<Integer, ? extends ItemStack> all(Material m) {
        return InvAlgo.all(this, m);
    }

    @Override
    public HashMap<Integer, ? extends ItemStack> all(ItemStack s) {
        return InvAlgo.all(this, s);
    }

    @Override
    public int first(Material m) {
        return InvAlgo.first(this, m);
    }

    @Override
    public int first(ItemStack s) {
        return InvAlgo.first(this, s);
    }

    @Override
    public int firstEmpty() {
        ItemStack[] c = getStorageContents();
        for (int i = 0; i < c.length; i++) {
            if (c[i] == null || c[i].getType().isAir()) {
                return i;
            }
        }
        return -1;
    }

    @Override
    public boolean isEmpty() {
        return InvAlgo.isEmpty(this);
    }

    @Override
    public void remove(Material m) {
        InvAlgo.remove(this, m);
    }

    @Override
    public void remove(ItemStack s) {
        InvAlgo.remove(this, s);
    }

    @Override
    public void clear(int slot) {
        setItem(slot, null);
    }

    @Override
    public void clear() {
        for (int i = 0; i < getSize(); i++) {
            setItem(i, null);
        }
    }

    @Override
    public int close() {
        player.closeInventory();
        return 1;
    }

    @Override
    public List<HumanEntity> getViewers() {
        List<HumanEntity> l = new ArrayList<>();
        l.add(player);
        return l;
    }

    @Override
    public ListIterator<ItemStack> iterator() {
        return java.util.Arrays.asList(getContents()).listIterator();
    }

    @Override
    public ListIterator<ItemStack> iterator(int index) {
        return java.util.Arrays.asList(getContents()).listIterator(index < 0 ? getSize() + index : index);
    }

    @Override
    public Location getLocation() {
        return player.getLocation();
    }

    @Override
    public HumanEntity getHolder() {
        return player;
    }

    @Override
    public InventoryHolder getHolder(boolean useSnapshot) {
        return player;
    }

    @Override
    public InventoryType getType() {
        return InventoryType.PLAYER;
    }
}
