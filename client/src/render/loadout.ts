import type { ClassId } from "../protocol/ClassId";

/** The models each class holds, by manifest name. Equipment replaces this in a later plan. */
export const LOADOUT: Record<ClassId, { right?: string; left?: string }> = {
  Knight: { right: "sword_1handed", left: "shield_round" },
  Barbarian: { right: "axe_1handed", left: "axe_1handed" },
  Rogue: { right: "dagger" },
  Ranger: { left: "bow_withString" },
  Engineer: { right: "shotgun" },
  Mage: { right: "staff", left: "spellbook_open" },
  Druid: { right: "druid_staff" },
};
