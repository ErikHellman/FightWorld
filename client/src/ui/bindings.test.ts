import { afterEach, describe, expect, it } from "vitest";
import type { Command, Device } from "../game/gamepad";
import { DEFAULT_KEYS } from "../game/keymap";
import { captureHint, inventoryHelp, keyLabel, label, moveKeysLabel, setKeys, settingsHelp, shopHelp, talentsHelp } from "./bindings";

const COMMANDS: Command[] = [
  "Attack",
  "Skill1",
  "Skill2",
  "Skill3",
  "Dodge",
  "PickUp",
  "Inventory",
  "HealthPotion",
  "ResourcePotion",
  "WorldLog",
  "Use",
  "Drop",
  "Close",
  "Settings",
];
const DEVICES: Device[] = ["keyboard", "touch", "xbox", "playstation", "nintendo", "generic"];

describe("label", () => {
  it("names a printed button for every command on every device", () => {
    for (const device of DEVICES) {
      for (const command of COMMANDS) {
        const name = label(command, device);
        expect(name, `${command} on ${device}`).not.toBe("");
        expect(name, `${command} on ${device}`).not.toMatch(/^Button /);
      }
    }
  });

  it("keeps the keyboard names", () => {
    expect(["Attack", "Skill1", "Skill2", "Skill3", "Dodge"].map((c) => label(c as Command, "keyboard"))).toEqual([
      "LMB",
      "RMB",
      "Q",
      "E",
      "Space",
    ]);
    expect(label("PickUp", "keyboard")).toBe("F");
  });

  it("uses each family's own names", () => {
    expect(label("Dodge", "playstation")).toBe("✕");
    expect(label("Attack", "playstation")).toBe("R2");
    expect(label("Dodge", "xbox")).toBe("A");
    expect(label("Skill2", "xbox")).toBe("LB");
    // The bottom button is B on a Nintendo pad.
    expect(label("Dodge", "nintendo")).toBe("B");
    expect(label("Attack", "generic")).toBe("RT");
    expect(label("WorldLog", "keyboard")).toBe("L");
    expect(label("WorldLog", "xbox")).toBe("↓");
  });
  it("names the on-screen buttons on a touch screen", () => {
    expect(label("Attack", "touch")).toBe("Attack");
    expect(label("PickUp", "touch")).toBe("Use");
    expect(label("Inventory", "touch")).toBe("Bag");
  });
  it("names the button that opens the settings as each pad prints it", () => {
    expect(label("Settings", "keyboard")).toBe("O");
    expect(label("Settings", "xbox")).toBe("Menu");
    expect(label("Settings", "playstation")).toBe("Options");
    expect(label("Settings", "nintendo")).toBe("+");
    expect(label("Settings", "generic")).toBe("Start");
  });
});

describe("hints", () => {
  it("explains the settings with the pad's buttons", () => {
    expect(settingsHelp("keyboard")).toBe("O or click the world: close");
    expect(settingsHelp("playstation")).toBe("D-pad: choose · ←/→: volume or quality · ✕: tick · ○: close");
  });
  it("asks for a click only with the mouse", () => {
    expect(captureHint("keyboard")).toContain("Click");
    expect(captureHint("xbox")).toBe("");
    expect(captureHint("touch")).toBe("");
  });

  it("explains the bags with the pad's buttons", () => {
    expect(inventoryHelp("keyboard")).toContain("Right-click");
    expect(inventoryHelp("playstation")).toContain("✕: wear or drink");
    expect(inventoryHelp("playstation")).toContain("○: close");
    expect(inventoryHelp("touch")).toContain("Hold: drop");
  });

  it("explains the shop with the pad's buttons", () => {
    expect(shopHelp("keyboard")).toBe("F or click the world: close");
    expect(shopHelp("xbox")).toContain("A: buy, sell or leave");
    expect(shopHelp("touch")).toContain("Tap: buy, sell or leave");
    expect(settingsHelp("touch")).toBe("Tap the world: close");
  });
});

describe("rebound keys", () => {
  afterEach(() => setKeys(DEFAULT_KEYS));

  it("names the player's own keys in every keyboard hint", () => {
    setKeys({
      ...DEFAULT_KEYS,
      Skill2: "KeyZ",
      Dodge: "ShiftLeft",
      PickUp: "KeyG",
      Inventory: "KeyB",
      Settings: "F10",
      Talents: "KeyN",
      MoveForward: "ArrowUp",
      MoveLeft: "ArrowLeft",
      MoveBack: "ArrowDown",
      MoveRight: "ArrowRight",
    });
    expect(label("Skill2", "keyboard")).toBe("Z");
    expect(label("Dodge", "keyboard")).toBe("Shift");
    expect(label("Close", "keyboard")).toBe("B");
    expect(label("Skill2", "xbox")).toBe("LB");
    expect(shopHelp("keyboard")).toBe("G or click the world: close");
    expect(settingsHelp("keyboard")).toBe("F10 or click the world: close");
    expect(inventoryHelp("keyboard")).toContain("B or click the world");
    expect(talentsHelp()).toBe("N or click the world: close");
    expect(moveKeysLabel()).toBe("↑ ← ↓ →");
    expect(keyLabel("PickUp")).toBe("G");
  });

  it("adds a key given to the right-click skill", () => {
    expect(label("Skill1", "keyboard")).toBe("RMB");
    setKeys({ ...DEFAULT_KEYS, Skill1: "KeyR" });
    expect(label("Skill1", "keyboard")).toBe("RMB/R");
  });

  it("starts from the defaults", () => {
    expect(moveKeysLabel()).toBe("W A S D");
    expect(talentsHelp()).toBe("T or click the world: close");
  });
});
