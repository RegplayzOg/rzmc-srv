package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenInventory;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.ListIterator;
import java.util.concurrent.atomic.AtomicLong;
import net.kyori.adventure.text.Component;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.entity.HumanEntity;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;
import org.bukkit.inventory.ItemStack;

public class RzmcInventory extends GenInventory {
    private static final AtomicLong IDS = new AtomicLong();
    private final long id = IDS.incrementAndGet();
    protected ItemStack[] items;
    protected final InventoryType type;
    protected final InventoryHolder holder;
    protected Component title;
    protected int maxStack = 64;
    protected final List<HumanEntity> viewers = new ArrayList<>();
    protected Location location;

    public RzmcInventory(InventoryHolder holder, InventoryType type, int size, Component title) {
        this.holder = holder;
        this.type = type;
        this.items = new ItemStack[size];
        this.title = title == null ? Component.translatable(titleKey(type)) : title;
    }

    static String titleKey(InventoryType t) {
        return switch (t) {
            case CHEST -> "container.chest";
            case DISPENSER -> "container.dispenser";
            case DROPPER -> "container.dropper";
            case FURNACE -> "container.furnace";
            case WORKBENCH -> "container.crafting";
            case ENCHANTING -> "container.enchant";
            case BREWING -> "container.brewing";
            case HOPPER -> "container.hopper";
            case ANVIL -> "container.repair";
            case BEACON -> "container.beacon";
            case SHULKER_BOX -> "container.shulkerBox";
            case BARREL -> "container.barrel";
            case LECTERN -> "container.lectern";
            default -> "container." + t.name().toLowerCase(java.util.Locale.ROOT);
        };
    }

    public long invId() {
        return id;
    }

    public Component title() {
        return title;
    }

    public void setTitle(Component c) {
        title = c;
    }

    public void viewerOpened(HumanEntity h) {
        if (!viewers.contains(h)) {
            viewers.add(h);
        }
    }

    public void viewerClosed(HumanEntity h) {
        viewers.remove(h);
    }

    public void refresh() {
        if (viewers.isEmpty()) {
            return;
        }
        String r = Ops.call("inventory.read", Long.toString(id));
        if (r != null && !r.isEmpty()) {
            List<ItemStack> l = ItemCodec.listFromJson(r);
            for (int i = 0; i < items.length && i < l.size(); i++) {
                items[i] = l.get(i);
            }
        }
    }

    protected void changed(int slot) {
        if (!viewers.isEmpty()) {
            Ops.call("inventory.slot", Long.toString(id), Integer.toString(slot), items[slot] == null ? "" : ItemCodec.itemJson(items[slot]));
        }
    }

    @Override
    protected String rzmcOwner() {
        return "inventory|" + id;
    }

    @Override
    public int getSize() {
        return items.length;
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
        refresh();
        ItemStack s = items[slot];
        return s == null || s.getType().isAir() ? null : s;
    }

    @Override
    public void setItem(int slot, ItemStack item) {
        items[slot] = item == null || item.getType().isAir() ? null : item;
        changed(slot);
    }

    @Override
    public HashMap<Integer, ItemStack> addItem(ItemStack... stacks) {
        refresh();
        return InvAlgo.add(this, stacks);
    }

    @Override
    public HashMap<Integer, ItemStack> removeItem(ItemStack... stacks) {
        refresh();
        return InvAlgo.remove(this, stacks, true);
    }

    @Override
    public HashMap<Integer, ItemStack> removeItemAnySlot(ItemStack... stacks) {
        refresh();
        return InvAlgo.remove(this, stacks, false);
    }

    @Override
    public ItemStack[] getContents() {
        refresh();
        ItemStack[] out = new ItemStack[items.length];
        for (int i = 0; i < out.length; i++) {
            out[i] = items[i] == null ? null : items[i].clone();
        }
        return out;
    }

    @Override
    public void setContents(ItemStack[] stacks) {
        if (items.length < stacks.length) {
            throw new IllegalArgumentException("Invalid inventory size (" + stacks.length + "); expected " + items.length + " or less");
        }
        for (int i = 0; i < items.length; i++) {
            setItem(i, i < stacks.length ? stacks[i] : null);
        }
    }

    @Override
    public ItemStack[] getStorageContents() {
        return getContents();
    }

    @Override
    public void setStorageContents(ItemStack[] stacks) {
        setContents(stacks);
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
        return InvAlgo.firstEmpty(this);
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
        InvAlgo.clear(this);
    }

    @Override
    public int close() {
        int n = viewers.size();
        for (HumanEntity h : new ArrayList<>(viewers)) {
            h.closeInventory();
        }
        return n;
    }

    @Override
    public List<HumanEntity> getViewers() {
        return new ArrayList<>(viewers);
    }

    @Override
    public InventoryType getType() {
        return type;
    }

    @Override
    public InventoryHolder getHolder() {
        return holder;
    }

    @Override
    public InventoryHolder getHolder(boolean useSnapshot) {
        return holder;
    }

    @Override
    public ListIterator<ItemStack> iterator() {
        return java.util.Arrays.asList(getContents()).listIterator();
    }

    @Override
    public ListIterator<ItemStack> iterator(int index) {
        return java.util.Arrays.asList(getContents()).listIterator(index < 0 ? items.length + index : index);
    }

    @Override
    public Location getLocation() {
        return location;
    }

    public void setLocation(Location l) {
        location = l;
    }

    @Override
    public boolean equals(Object o) {
        return this == o;
    }

    @Override
    public int hashCode() {
        return System.identityHashCode(this);
    }

    public static Inventory create(InventoryHolder holder, int size, Component title) {
        if (size % 9 != 0 || size < 9 || size > 54) {
            throw new IllegalArgumentException("Size for custom inventory must be a multiple of 9 between 9 and 54 slots (got " + size + ")");
        }
        return new RzmcInventory(holder, InventoryType.CHEST, size, title);
    }

    public static Inventory create(InventoryHolder holder, InventoryType type, Component title) {
        if (!type.isCreatable()) {
            throw new IllegalArgumentException("Cannot open an inventory of type " + type);
        }
        return new RzmcInventory(holder, type, type.getDefaultSize(), title);
    }
}
