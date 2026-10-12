import { describe, expect, it } from "vitest";
import type { WorldInfo } from "../protocol/WorldInfo";
import { WORLD_KEY, isFull, pickWorld, rememberWorld, rememberedWorld, worldLabel } from "./worlds";

function memory(): Storage {
  const data = new Map<string, string>();
  return { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => void data.set(k, v) } as Storage;
}

const world = (id: number, name: string, online: number, capacity = 60): WorldInfo => ({ id, name, online, capacity });

describe("picking a world", () => {
  const worlds = [world(0, "Ashvale", 12), world(1, "Brightmoor", 40), world(2, "Cinderfell", 60)];

  it("offers the world last played while it has room", () => {
    expect(pickWorld(worlds, 0)).toBe(0);
  });

  it("otherwise offers the fullest world that is not full", () => {
    expect(pickWorld(worlds, null)).toBe(1);
    expect(pickWorld(worlds, 2)).toBe(1);
    expect(pickWorld(worlds, 7)).toBe(1);
  });

  it("offers nothing when every world is full, and the first of equals otherwise", () => {
    expect(pickWorld([world(0, "Ashvale", 60), world(1, "Brightmoor", 61)], null)).toBeNull();
    expect(pickWorld([world(0, "Ashvale", 0), world(1, "Brightmoor", 0)], null)).toBe(0);
    expect(pickWorld([], null)).toBeNull();
  });

  it("says how many are in a world, or that it is full", () => {
    expect(worldLabel(worlds[0])).toBe("Ashvale — 12 online");
    expect(isFull(worlds[2])).toBe(true);
    expect(worldLabel(worlds[2])).toBe("Cinderfell (full)");
  });

  it("remembers the world last entered, and survives nonsense or no storage", () => {
    const store = memory();
    expect(rememberedWorld(store)).toBeNull();
    rememberWorld(store, 3);
    expect(rememberedWorld(store)).toBe(3);
    store.setItem(WORLD_KEY, "elsewhere");
    expect(rememberedWorld(store)).toBeNull();
    expect(rememberedWorld(null)).toBeNull();
    rememberWorld(null, 1);
  });
});
