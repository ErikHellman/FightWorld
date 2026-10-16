import { describe, expect, it } from "vitest";
import type { InventoryView } from "../protocol/InventoryView";
import type { ItemInfo } from "../protocol/ItemInfo";
import { nearestDrop } from "../render/drops";
import { buyable, coinModel, forSale, itemLabel, potionCount, slotAction } from "./items";

const item = (id: number, over: Partial<ItemInfo>): ItemInfo => ({
  id,
  name: `Item ${id}`,
  model: "m",
  rarity: "Common",
  slot: null,
  class: null,
  potion: null,
  max_stack: 1,
  value: 1,
  price: null,
  effect: "",
  ...over,
});

const items = [
  item(0, { name: "Sword", slot: "Weapon", class: "Knight" }),
  item(1, { name: "Health Potion", potion: "Health", max_stack: 5 }),
  item(2, { name: "Gem", max_stack: 5 }),
  item(3, { name: "Lucky Coin", slot: "Trinket" }),
];

describe("items", () => {
  it("counts potions of a kind across stacks", () => {
    const slots: InventoryView["slots"] = Array(16).fill(null);
    slots[0] = { item: 1, count: 5 };
    slots[4] = { item: 1, count: 2 };
    slots[5] = { item: 2, count: 3 };
    const bag: InventoryView = { gold: 0, slots, weapon: null, offhand: null, trinket: null, talents: [] };
    expect(potionCount(bag, items, "Health")).toBe(7);
    expect(potionCount(bag, items, "Resource")).toBe(0);
  });

  it("knows what clicking an item does", () => {
    expect(slotAction(items[0], "Knight")).toBe("Equip");
    expect(slotAction(items[0], "Mage")).toBeNull();
    expect(slotAction(items[1], "Mage")).toBe("Drink");
    expect(slotAction(items[2], "Mage")).toBeNull();
    expect(slotAction(items[3], "Rogue")).toBe("Equip");
  });

  it("picks a coin pile by amount and labels stacks", () => {
    expect(coinModel(5)).toBe("coin_stack_small");
    expect(coinModel(50)).toBe("coin_stack_medium");
    expect(coinModel(500)).toBe("coin_stack_large");
    expect(itemLabel(items[1], 3)).toBe("Health Potion ×3");
    expect(itemLabel(items[0], 1)).toBe("Sword");
  });
});

describe("nearestDrop", () => {
  it("finds the closest drop within reach", () => {
    const drops = [
      { id: 1, x: 0, z: 2, label: "Gem" },
      { id: 2, x: 0, z: 1, label: "Sword" },
      { id: 3, x: 10, z: 0, label: "Far" },
    ];
    expect(nearestDrop(drops, 0, 0)?.id).toBe(2);
    expect(nearestDrop(drops, 10, 3)).toBeNull();
    expect(nearestDrop([], 0, 0)).toBeNull();
  });
});

describe("the innkeeper's shop", () => {
  const stock = [
    item(0, { name: "Sword", slot: "Weapon", class: "Knight", price: 20 }),
    item(1, { name: "Health Potion", potion: "Health", max_stack: 5, price: 20 }),
    item(2, { name: "Staff", slot: "Weapon", class: "Mage", price: 20 }),
    item(3, { name: "Gem", max_stack: 5 }),
  ];
  const bags = (gold: number, filled: number, stack: { item: number; count: number } | null = null): InventoryView => {
    const slots: InventoryView["slots"] = Array(16).fill(null);
    for (let i = 0; i < filled; i++) slots[i] = { item: 3, count: 5 };
    if (stack) slots[15] = stack;
    return { gold, slots, weapon: null, offhand: null, trinket: null, talents: [] };
  };

  it("offers potions and the buyer's own class gear", () => {
    expect(forSale(stock, "Knight").map((i) => i.name)).toEqual(["Sword", "Health Potion"]);
  });

  it("knows when the gold or the room is missing", () => {
    expect(buyable(stock[1], bags(20, 0), stock)).toBe("ok");
    expect(buyable(stock[1], bags(19, 0), stock)).toBe("gold");
    expect(buyable(stock[0], bags(100, 16), stock)).toBe("room");
    // A full bag still takes a potion that tops up a stack.
    expect(buyable(stock[1], bags(100, 15, { item: 1, count: 4 }), stock)).toBe("ok");
    expect(buyable(stock[1], bags(100, 15, { item: 1, count: 5 }), stock)).toBe("room");
  });
});
