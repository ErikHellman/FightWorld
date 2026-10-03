import { describe, expect, it } from "vitest";
import { partVisible } from "./appearance";

const all = { show_headgear: true, show_back: true };
const bare = { show_headgear: false, show_back: false };

describe("partVisible", () => {
  it("shows everything by default", () => {
    for (const part of ["Knight_Body", "Knight_Helmet", "Knight_Cape", "Ranger_Quiver", "Engineer_Goggles"]) {
      expect(partVisible(part, all)).toBe(true);
    }
  });

  it("hides headgear of every class", () => {
    for (const part of ["Knight_Helmet", "Knight_HelmetVisor", "Barbarian_BearHat", "Mage_Hat", "Engineer_Goggles"]) {
      expect(partVisible(part, { ...all, show_headgear: false })).toBe(false);
      expect(partVisible(part, { ...all, show_back: false })).toBe(true);
    }
  });

  it("hides back items of every class", () => {
    for (const part of ["Knight_Cape", "Rogue_Cape", "Ranger_Quiver", "Druid_Backpack", "Engineer_Backpack"]) {
      expect(partVisible(part, { ...all, show_back: false })).toBe(false);
      expect(partVisible(part, { ...all, show_headgear: false })).toBe(true);
    }
  });

  it("never hides the body", () => {
    for (const part of ["Mage_Head", "Mage_Body", "Mage_ArmLeft", "Mage_LegRight", "Rig_Medium", ""]) {
      expect(partVisible(part, bare)).toBe(true);
    }
  });
});
