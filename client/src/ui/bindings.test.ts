import { describe, expect, it } from "vitest";
import type { Command, Device } from "../game/gamepad";
import { captureHint, inventoryHelp, label, shopHelp } from "./bindings";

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
];
const DEVICES: Device[] = ["keyboard", "xbox", "playstation", "nintendo", "generic"];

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
    expect(label("WorldLog", "xbox")).toBe("View");
    expect(label("WorldLog", "playstation")).toBe("Create");
  });
});

describe("hints", () => {
  it("asks for a click only with the mouse", () => {
    expect(captureHint("keyboard")).toContain("Click");
    expect(captureHint("xbox")).toBe("");
  });

  it("explains the bags with the pad's buttons", () => {
    expect(inventoryHelp("keyboard")).toContain("Right-click");
    expect(inventoryHelp("playstation")).toContain("✕: wear or drink");
    expect(inventoryHelp("playstation")).toContain("○: close");
  });

  it("explains the shop with the pad's buttons", () => {
    expect(shopHelp("keyboard")).toBe("F or click the world: close");
    expect(shopHelp("xbox")).toContain("A: buy, sell or leave");
  });
});
