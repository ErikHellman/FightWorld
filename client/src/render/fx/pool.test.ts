import { describe, expect, it } from "vitest";
import { CappedList } from "./pool";

describe("CappedList", () => {
  it("drops the oldest when full", () => {
    const dropped: number[] = [];
    const list = new CappedList<number>(3, (n) => dropped.push(n));
    for (let i = 1; i <= 5; i++) list.add(i);
    expect(list.items).toEqual([3, 4, 5]);
    expect(dropped).toEqual([1, 2]);
  });

  it("drops what retain turns down and keeps the order of the rest", () => {
    const dropped: number[] = [];
    const list = new CappedList<number>(5, (n) => dropped.push(n));
    for (let i = 1; i <= 5; i++) list.add(i);
    list.retain((n) => n % 2 === 1);
    expect(list.items).toEqual([1, 3, 5]);
    expect(dropped).toEqual([2, 4]);
  });
});
