import type { ClassId } from "../protocol/ClassId";
import type { InventoryView } from "../protocol/InventoryView";
import type { ItemInfo } from "../protocol/ItemInfo";
import type { PotionKind } from "../protocol/PotionKind";
import type { Rarity } from "../protocol/Rarity";

export const RARITY_COLORS: Record<Rarity, string> = { Common: "#c9a36b", Rare: "#4fa3e0", Epic: "#b56be0", Legendary: "#ff9f1a" };

/** How many potions of `kind` the bags hold. */
export function potionCount(inventory: InventoryView, items: ItemInfo[], kind: PotionKind): number {
  return inventory.slots.reduce((sum, stack) => (stack && items[stack.item]?.potion === kind ? sum + stack.count : sum), 0);
}

/** What clicking an item in the bags does for a character of `cls`, if anything. */
export function slotAction(item: ItemInfo, cls: ClassId): "Equip" | "Drink" | null {
  if (item.potion) return "Drink";
  if (item.slot && (item.class === null || item.class === cls)) return "Equip";
  return null;
}

/** The coin pile drawn for gold on the ground. */
export function coinModel(gold: number): string {
  return gold < 20 ? "coin_stack_small" : gold < 100 ? "coin_stack_medium" : "coin_stack_large";
}

export function itemLabel(item: ItemInfo, count: number): string {
  return count > 1 ? `${item.name} ×${count}` : item.name;
}

/** What the innkeeper offers a character of `cls`: potions, and gear that class wears. */
export function forSale(items: ItemInfo[], cls: ClassId): ItemInfo[] {
  return items.filter((i) => i.price !== null && (i.class === null || i.class === cls));
}

/** Whether buying one `item` would go through, or what stops it. Mirrors `buy` in crates/game/src/world/inn.rs. */
export function buyable(item: ItemInfo, inventory: InventoryView, items: ItemInfo[]): "ok" | "gold" | "room" {
  if (item.price === null || inventory.gold < item.price) return "gold";
  const room = inventory.slots.some(
    (s) => s === null || (s.item === item.id && s.count < (items[s.item]?.max_stack ?? 1)),
  );
  return room ? "ok" : "room";
}
