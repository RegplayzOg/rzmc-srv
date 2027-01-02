package dev.rzmc.bridge;

import java.util.HashMap;
import java.util.Map;
import org.bukkit.Material;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemStack;

public final class InvAlgo {
    private InvAlgo() {
    }

    public static ItemStack[] storage(Inventory inv) {
        return inv.getStorageContents();
    }

    public static HashMap<Integer, ItemStack> add(Inventory inv, ItemStack[] items) {
        HashMap<Integer, ItemStack> left = new HashMap<>();
        ItemStack[] storage = inv.getStorageContents();
        int offset = inv.getContents().length - storage.length;
        for (int i = 0; i < items.length; i++) {
            ItemStack item = items[i];
            if (item == null || item.getType().isAir() || item.getAmount() <= 0) {
                continue;
            }
            int remaining = item.getAmount();
            int max = Math.max(item.getMaxStackSize(), 1);
            if (inv.getMaxStackSize() > 0 && inv.getMaxStackSize() < max) {
                max = inv.getMaxStackSize();
            }
            for (int s = 0; s < storage.length && remaining > 0; s++) {
                ItemStack cur = storage[s];
                if (cur != null && !cur.getType().isAir() && cur.isSimilar(item) && cur.getAmount() < max) {
                    int can = Math.min(max - cur.getAmount(), remaining);
                    cur.setAmount(cur.getAmount() + can);
                    storage[s] = cur;
                    remaining -= can;
                }
            }
            for (int s = 0; s < storage.length && remaining > 0; s++) {
                ItemStack cur = storage[s];
                if (cur == null || cur.getType().isAir()) {
                    ItemStack put = item.clone();
                    int n = Math.min(max, remaining);
                    put.setAmount(n);
                    storage[s] = put;
                    remaining -= n;
                }
            }
            if (remaining > 0) {
                ItemStack rest = item.clone();
                rest.setAmount(remaining);
                left.put(i, rest);
            }
        }
        for (int s = 0; s < storage.length; s++) {
            inv.setItem(s + offset, storage[s]);
        }
        return left;
    }

    public static HashMap<Integer, ItemStack> remove(Inventory inv, ItemStack[] items, boolean storageOnly) {
        HashMap<Integer, ItemStack> left = new HashMap<>();
        ItemStack[] contents = storageOnly ? inv.getStorageContents() : inv.getContents();
        for (int i = 0; i < items.length; i++) {
            ItemStack item = items[i];
            if (item == null) {
                continue;
            }
            int toDelete = item.getAmount();
            for (int s = 0; s < contents.length && toDelete > 0; s++) {
                ItemStack cur = contents[s];
                if (cur == null || !cur.isSimilar(item)) {
                    continue;
                }
                if (cur.getAmount() <= toDelete) {
                    toDelete -= cur.getAmount();
                    contents[s] = null;
                } else {
                    cur.setAmount(cur.getAmount() - toDelete);
                    toDelete = 0;
                }
            }
            if (toDelete > 0) {
                ItemStack rest = item.clone();
                rest.setAmount(toDelete);
                left.put(i, rest);
            }
        }
        for (int s = 0; s < contents.length; s++) {
            inv.setItem(s, contents[s]);
        }
        return left;
    }

    public static boolean contains(Inventory inv, Material m) {
        for (ItemStack s : inv.getContents()) {
            if (s != null && s.getType() == m) {
                return true;
            }
        }
        return false;
    }

    public static boolean contains(Inventory inv, ItemStack item) {
        if (item == null) {
            return false;
        }
        for (ItemStack s : inv.getContents()) {
            if (item.equals(s)) {
                return true;
            }
        }
        return false;
    }

    public static boolean contains(Inventory inv, Material m, int amount) {
        if (amount <= 0) {
            return true;
        }
        for (ItemStack s : inv.getContents()) {
            if (s != null && s.getType() == m && (amount -= s.getAmount()) <= 0) {
                return true;
            }
        }
        return false;
    }

    public static boolean contains(Inventory inv, ItemStack item, int amount) {
        if (item == null) {
            return false;
        }
        if (amount <= 0) {
            return true;
        }
        for (ItemStack s : inv.getContents()) {
            if (item.equals(s) && --amount <= 0) {
                return true;
            }
        }
        return false;
    }

    public static boolean containsAtLeast(Inventory inv, ItemStack item, int amount) {
        if (item == null) {
            return false;
        }
        if (amount <= 0) {
            return true;
        }
        for (ItemStack s : inv.getContents()) {
            if (item.isSimilar(s) && (amount -= s.getAmount()) <= 0) {
                return true;
            }
        }
        return false;
    }

    public static HashMap<Integer, ItemStack> all(Inventory inv, Material m) {
        HashMap<Integer, ItemStack> out = new HashMap<>();
        ItemStack[] c = inv.getContents();
        for (int i = 0; i < c.length; i++) {
            if (c[i] != null && c[i].getType() == m) {
                out.put(i, c[i]);
            }
        }
        return out;
    }

    public static HashMap<Integer, ItemStack> all(Inventory inv, ItemStack item) {
        HashMap<Integer, ItemStack> out = new HashMap<>();
        if (item != null) {
            ItemStack[] c = inv.getContents();
            for (int i = 0; i < c.length; i++) {
                if (item.equals(c[i])) {
                    out.put(i, c[i]);
                }
            }
        }
        return out;
    }

    public static int first(Inventory inv, Material m) {
        ItemStack[] c = inv.getContents();
        for (int i = 0; i < c.length; i++) {
            if (c[i] != null && c[i].getType() == m) {
                return i;
            }
        }
        return -1;
    }

    public static int first(Inventory inv, ItemStack item) {
        if (item == null) {
            return -1;
        }
        ItemStack[] c = inv.getContents();
        for (int i = 0; i < c.length; i++) {
            if (item.equals(c[i])) {
                return i;
            }
        }
        return -1;
    }

    public static int firstEmpty(Inventory inv) {
        ItemStack[] c = inv.getStorageContents();
        int off = inv.getContents().length - c.length;
        for (int i = 0; i < c.length; i++) {
            if (c[i] == null || c[i].getType().isAir()) {
                return i + off;
            }
        }
        return -1;
    }

    public static boolean isEmpty(Inventory inv) {
        for (ItemStack s : inv.getContents()) {
            if (s != null && !s.getType().isAir()) {
                return false;
            }
        }
        return true;
    }

    public static void remove(Inventory inv, Material m) {
        ItemStack[] c = inv.getContents();
        for (int i = 0; i < c.length; i++) {
            if (c[i] != null && c[i].getType() == m) {
                inv.setItem(i, null);
            }
        }
    }

    public static void remove(Inventory inv, ItemStack item) {
        ItemStack[] c = inv.getContents();
        for (int i = 0; i < c.length; i++) {
            if (c[i] != null && c[i].equals(item)) {
                inv.setItem(i, null);
            }
        }
    }

    public static void clear(Inventory inv) {
        for (int i = 0; i < inv.getContents().length; i++) {
            inv.setItem(i, null);
        }
    }

    public static Map<Integer, ItemStack> nonEmpty(Inventory inv) {
        Map<Integer, ItemStack> out = new HashMap<>();
        ItemStack[] c = inv.getContents();
        for (int i = 0; i < c.length; i++) {
            if (c[i] != null && !c[i].getType().isAir()) {
                out.put(i, c[i]);
            }
        }
        return out;
    }
}
