import { describe, expect, it } from "vitest";
import type { InventoryView } from "../protocol/InventoryView";
import type { ItemInfo } from "../protocol/ItemInfo";
import { drank, inventorySounds } from "./interface";

const item = (id: number, potion: ItemInfo["potion"] = null): ItemInfo => ({
  id,
  name: `Item ${id}`,
  model: "coin",
  rarity: "Common",
  slot: potion ? null : "Weapon",
  class: null,
  potion,
  max_stack: potion ? 5 : 1,
  value: 1,
  price: null,
  effect: "",
});
/** Two swords and a health potion. */
const ITEMS = [item(0), item(1), item(2, "Health")];

/** Bags holding `stacks` ([item, count]) in their first slots. */
function bags(gold: number, stacks: [number, number][], weapon: number | null = null): InventoryView {
  const slots: InventoryView["slots"] = Array.from({ length: 16 }, () => null);
  stacks.forEach(([id, count], i) => {
    slots[i] = { item: id, count };
  });
  return { gold, slots, weapon, offhand: null, trinket: null, talents: [] };
}

const CLOSED = { bags: false, shop: false, died: false };
const BAGS = { bags: true, shop: false, died: false };
const SHOP = { bags: false, shop: true, died: false };

describe("inventorySounds", () => {
  it("is quiet for the first bags it sees", () => {
    expect(inventorySounds(null, bags(10, [[0, 1]]), ITEMS, CLOSED)).toEqual([]);
  });

  it("clinks for gold picked up or a sale, and for gold spent in the shop", () => {
    expect(inventorySounds(bags(10, []), bags(15, []), ITEMS, CLOSED)).toEqual(["ui.coins"]);
    expect(inventorySounds(bags(10, [[0, 1]]), bags(14, []), ITEMS, SHOP)).toEqual(["ui.coins"]);
    expect(inventorySounds(bags(10, []), bags(5, [[0, 1]]), ITEMS, SHOP)).toEqual(["ui.coins"]);
  });

  it("picks up what lands in the bags", () => {
    expect(inventorySounds(bags(10, []), bags(10, [[0, 1]]), ITEMS, CLOSED)).toEqual(["ui.pickup"]);
    expect(inventorySounds(bags(10, [[2, 1]]), bags(10, [[2, 2]]), ITEMS, BAGS)).toEqual(["ui.pickup"]);
  });

  it("rattles gear worn or taken off with the bags open", () => {
    expect(inventorySounds(bags(10, [[0, 1]]), bags(10, [], 0), ITEMS, BAGS)).toEqual(["ui.equip"]);
    expect(inventorySounds(bags(10, [], 0), bags(10, [[0, 1]]), ITEMS, BAGS)).toEqual(["ui.equip"]);
  });

  it("thuds for what is dropped from the open bags", () => {
    expect(inventorySounds(bags(10, [[0, 1]]), bags(10, []), ITEMS, BAGS)).toEqual(["ui.drop"]);
  });

  it("is quiet for losses on death", () => {
    expect(inventorySounds(bags(10, [[0, 1], [1, 1]], 1), bags(5, [[0, 1]]), ITEMS, CLOSED)).toEqual([]);
  });

  it("is quiet for losses on death with the bags open", () => {
    const died = { bags: true, shop: false, died: true };
    expect(inventorySounds(bags(10, [[0, 1], [1, 1]], 1), bags(5, [[0, 1]]), ITEMS, died)).toEqual([]);
    expect(inventorySounds(bags(10, [[0, 1], [1, 1]]), bags(5, [[0, 1]]), ITEMS, died)).toEqual([]);
  });

  it("leaves a drunk potion to the drink sound", () => {
    expect(inventorySounds(bags(10, [[2, 2]]), bags(10, [[2, 1]]), ITEMS, BAGS)).toEqual([]);
    expect(inventorySounds(bags(10, [[2, 2]]), bags(10, [[2, 1]]), ITEMS, CLOSED)).toEqual([]);
  });
});

describe("drank", () => {
  it("hears a drink when the potion cooldown starts again", () => {
    expect(drank(null, { potion_cooldown: 8 })).toBe(false);
    expect(drank({ potion_cooldown: 0 }, { potion_cooldown: 7.95 })).toBe(true);
    expect(drank({ potion_cooldown: 5 }, { potion_cooldown: 4.95 })).toBe(false);
  });
});
