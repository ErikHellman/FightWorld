import { describe, expect, it } from "vitest";
import { FirstSteps, STEPS, gained } from "./firstSteps";

function memory(): Storage {
  const data = new Map<string, string>();
  return { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => void data.set(k, v) } as Storage;
}

describe("first steps", () => {
  it("are remembered per character until all are taken", () => {
    const store = memory();
    const steps = new FirstSteps(store, "Ada");
    expect(steps.take("move")).toBe(true);
    expect(steps.take("move")).toBe(false);
    const again = new FirstSteps(store, "ADA");
    expect(again.has("move")).toBe(true);
    expect(new FirstSteps(store, "Bo").has("move")).toBe(false);
    for (const s of STEPS) again.take(s.id);
    expect(again.finished).toBe(true);
  });

  it("stay hidden once hidden, and survive broken storage", () => {
    const store = memory();
    new FirstSteps(store, "Ada").hide();
    expect(new FirstSteps(store, "Ada").hidden).toBe(true);
    store.setItem("fightworld.firstSteps.cy", "nope");
    expect(new FirstSteps(store, "Cy").hidden).toBe(false);
    expect(new FirstSteps(null, "Dee").take("loot")).toBe(true);
  });
});

describe("a pick-up", () => {
  const bag = (gold: number, count: number) => ({ gold, slots: [count ? { item: 1, count } : null, null], weapon: null, offhand: null, trinket: null, talents: [] });
  it("is gold or items gained", () => {
    expect(gained(bag(0, 0), bag(5, 0))).toBe(true);
    expect(gained(bag(5, 1), bag(5, 2))).toBe(true);
    expect(gained(bag(5, 2), bag(0, 1))).toBe(false);
  });
});
