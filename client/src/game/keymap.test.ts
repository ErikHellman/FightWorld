import { describe, expect, it } from "vitest";
import { DEFAULT_KEYS, KEY_ACTIONS, actionFor, bindable, keyName, loadKeys, rebind, unbind } from "./keymap";

describe("keyName", () => {
  it("names letters, digits and the number pad as printed", () => {
    expect(keyName("KeyQ")).toBe("Q");
    expect(keyName("Digit1")).toBe("1");
    expect(keyName("Numpad4")).toBe("Num 4");
    expect(keyName("Space")).toBe("Space");
    expect(keyName("ShiftLeft")).toBe("Shift");
    expect(keyName("ArrowUp")).toBe("↑");
    expect(keyName("Semicolon")).toBe(";");
    expect(keyName("F5")).toBe("F5");
    expect(keyName(null)).toBe("");
  });
});

describe("bindings", () => {
  it("lists every action once, and the defaults give each its own key", () => {
    expect(new Set(KEY_ACTIONS.map(([a]) => a)).size).toBe(KEY_ACTIONS.length);
    expect(Object.keys(DEFAULT_KEYS).sort()).toEqual(KEY_ACTIONS.map(([a]) => a).sort());
    const used = Object.values(DEFAULT_KEYS).filter((c) => c !== null);
    expect(new Set(used).size).toBe(used.length);
  });

  it("finds the action for a key, with the number pad's Enter opening the chat too", () => {
    expect(actionFor(DEFAULT_KEYS, "KeyQ")).toBe("Skill2");
    expect(actionFor(DEFAULT_KEYS, "KeyW")).toBe("MoveForward");
    expect(actionFor(DEFAULT_KEYS, "NumpadEnter")).toBe("Chat");
    expect(actionFor(DEFAULT_KEYS, "KeyZ")).toBeNull();
    const moved = { ...DEFAULT_KEYS, Chat: "KeyC" };
    expect(actionFor(moved, "NumpadEnter")).toBeNull();
    expect(actionFor(moved, "KeyC")).toBe("Chat");
  });

  it("refuses Esc and the system keys", () => {
    expect(bindable("Escape")).toBe(false);
    expect(bindable("MetaLeft")).toBe(false);
    expect(bindable("")).toBe(false);
    expect(bindable("KeyZ")).toBe(true);
    const r = rebind(DEFAULT_KEYS, "Dodge", "Escape");
    expect(r.ok).toBe(false);
  });
});

describe("rebind", () => {
  it("moves an action to a free key", () => {
    const r = rebind(DEFAULT_KEYS, "Dodge", "ShiftLeft");
    expect(r).toEqual({ ok: true, keys: { ...DEFAULT_KEYS, Dodge: "ShiftLeft" }, note: "" });
  });

  it("swaps with the action that had the key", () => {
    const r = rebind(DEFAULT_KEYS, "Skill2", "KeyE");
    expect(r.ok).toBe(true);
    if (!r.ok) return;
    expect(r.keys.Skill2).toBe("KeyE");
    expect(r.keys.Skill3).toBe("KeyQ");
    expect(r.note).toBe("Third skill moved to Q.");
  });

  it("refuses a taken key for an action with no key to give back", () => {
    const r = rebind(DEFAULT_KEYS, "Skill1", "KeyQ");
    expect(r).toEqual({ ok: false, note: "Q is already Second skill." });
    const free = rebind(DEFAULT_KEYS, "Skill1", "KeyR");
    expect(free.ok && free.keys.Skill1).toBe("KeyR");
  });

  it("leaves the input alone", () => {
    const keys = { ...DEFAULT_KEYS };
    rebind(keys, "Skill2", "KeyE");
    expect(keys).toEqual(DEFAULT_KEYS);
  });

  it("unbinds only what may go without a key", () => {
    const keys = { ...DEFAULT_KEYS, Skill1: "KeyR" };
    expect(unbind(keys, "Skill1").Skill1).toBeNull();
    expect(unbind(keys, "Dodge").Dodge).toBe("Space");
  });
});

describe("loadKeys", () => {
  it("defaults when nothing was saved", () => {
    expect(loadKeys(undefined)).toEqual(DEFAULT_KEYS);
    expect(loadKeys("KeyQ")).toEqual(DEFAULT_KEYS);
  });

  it("keeps good keys and defaults the rest", () => {
    expect(loadKeys({ Dodge: "ShiftLeft", Skill1: "KeyR", Chat: null, Inventory: "Escape", Bogus: "KeyZ" })).toEqual({
      ...DEFAULT_KEYS,
      Dodge: "ShiftLeft",
      Skill1: "KeyR",
    });
    expect(loadKeys({ Skill1: "KeyR" }).Skill1).toBe("KeyR");
    expect(loadKeys({ Skill1: null }).Skill1).toBeNull();
  });

  it("drops a save that puts one key on two actions", () => {
    expect(loadKeys({ Dodge: "KeyQ" })).toEqual(DEFAULT_KEYS);
  });
});
