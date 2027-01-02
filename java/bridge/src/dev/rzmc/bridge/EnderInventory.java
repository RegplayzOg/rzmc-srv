package dev.rzmc.bridge;

import java.util.List;
import java.util.UUID;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.inventory.ItemStack;

public final class EnderInventory extends RzmcInventory {
    private final UUID owner;

    public EnderInventory(RzmcPlayer owner) {
        super(owner, InventoryType.ENDER_CHEST, 27, null);
        this.owner = owner.getUniqueId();
    }

    @Override
    public void refresh() {
        String r = Ops.call("player.ender.read", owner.toString());
        if (r != null && !r.isEmpty()) {
            List<ItemStack> l = ItemCodec.listFromJson(r);
            for (int i = 0; i < items.length && i < l.size(); i++) {
                items[i] = l.get(i);
            }
        }
    }

    @Override
    protected void changed(int slot) {
        Ops.call("player.ender.slot", owner.toString(), Integer.toString(slot), items[slot] == null ? "" : ItemCodec.itemJson(items[slot]));
    }
}
