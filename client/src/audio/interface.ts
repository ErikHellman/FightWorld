import type { InventoryView } from "../protocol/InventoryView";
import type { ItemInfo } from "../protocol/ItemInfo";
import type { SelfState } from "../protocol/SelfState";
import type { SoundId } from "./ids";

/** Which menus are open (the player's own hands are on the bags only while one is), and whether the change is what dying cost. */
export interface MenusOpen {
  bags: boolean;
  shop: boolean;
  /** The player has just died: the change is the losses, not anything they did. */
  died: boolean;
}

/** Items carried, worn ones included; potions only when `potions`. */
function carried(view: InventoryView, items: ItemInfo[], potions: boolean): number {
  let n = 0;
  for (const stack of view.slots) if (stack && (potions || !items[stack.item]?.potion)) n += stack.count;
  for (const worn of [view.weapon, view.offhand, view.trinket]) if (worn !== null) n += 1;
  return n;
}

const worn = (view: InventoryView) => `${view.weapon},${view.offhand},${view.trinket}`;

/**
 * The interface sounds for a change of the player's bags: coins for gold picked up, sold for or
 * spent in the shop; gear worn or taken off and items dropped, with the bags open; anything that
 * arrives outside the shop. Nothing for the first bags, for losses on death or for a potion drunk
 * (the drink has its own sound, from the potion cooldown).
 */
export function inventorySounds(before: InventoryView | null, after: InventoryView, items: ItemInfo[], open: MenusOpen): SoundId[] {
  if (!before || open.died) return [];
  const sounds: SoundId[] = [];
  if (after.gold > before.gold || (after.gold < before.gold && open.shop)) sounds.push("ui.coins");
  if (open.shop) return sounds;
  if (open.bags && worn(after) !== worn(before)) return [...sounds, "ui.equip"];
  if (carried(after, items, true) > carried(before, items, true)) sounds.push("ui.pickup");
  else if (open.bags && carried(after, items, false) < carried(before, items, false)) sounds.push("ui.drop");
  return sounds;
}

/** Whether the player just drank: the potion cooldown started again. */
export function drank(before: Pick<SelfState, "potion_cooldown"> | null, after: Pick<SelfState, "potion_cooldown">): boolean {
  return before !== null && after.potion_cooldown > before.potion_cooldown + 0.5;
}
