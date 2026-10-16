import { describe, expect, it } from "vitest";
import { BLOCKED_KEY, BlockList, localCommand } from "./blockList";

function memory(): Storage {
  const data = new Map<string, string>();
  return { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => void data.set(k, v) } as Storage;
}

describe("the block list", () => {
  it("hides a player's chat whatever the case, and remembers it", () => {
    const store = memory();
    const blocks = new BlockList(store);
    expect(localCommand("/block Bo", blocks, "Ada")).toEqual(["You will no longer see chat from Bo."]);
    expect(blocks.has("bo")).toBe(true);
    expect(new BlockList(store).has("BO")).toBe(true);
    expect(localCommand("/blocked", blocks, "Ada")).toEqual(["You hide chat from bo."]);
    expect(localCommand("/unblock bo", blocks, "Ada")).toEqual(["You will see chat from bo again."]);
    expect(blocks.has("Bo")).toBe(false);
  });

  it("refuses to block yourself and leaves other commands to the server", () => {
    const blocks = new BlockList(memory());
    expect(localCommand("/block ada", blocks, "Ada")).toEqual(["You cannot block yourself."]);
    expect(localCommand("/block", blocks, "Ada")).toEqual(["Write it as /block <name>."]);
    expect(localCommand("/report Bo rude", blocks, "Ada")).toBeNull();
    expect(localCommand("hello", blocks, "Ada")).toBeNull();
  });

  it("survives a broken saved list", () => {
    const store = memory();
    store.setItem(BLOCKED_KEY, "{not json");
    expect(new BlockList(store).list()).toEqual([]);
    expect(new BlockList(null).set("bo", true)).toBe(true);
  });
});
