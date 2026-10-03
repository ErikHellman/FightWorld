import type { ClassId } from "../protocol/ClassId";
import type { MonsterKind } from "../protocol/MonsterKind";

/** What each class holds in the character preview, by manifest name. */
export const LOADOUT: Record<ClassId, { right?: string; left?: string }> = {
  Knight: { right: "sword_1handed", left: "shield_round" },
  Barbarian: { right: "axe_1handed", left: "axe_1handed" },
  Rogue: { right: "dagger" },
  Ranger: { left: "bow_withString" },
  Engineer: { right: "shotgun" },
  Mage: { right: "staff", left: "spellbook_open" },
  Druid: { right: "druid_staff" },
};

/** Held models that are built along other axes than the Adventurers ones, turned to match. */
export const HELD_ROTATION: Record<string, [number, number, number]> = {
  bow_A_withString: [0, Math.PI / 2, 0],
  bow_C_withString: [0, Math.PI / 2, 0],
};

/** Which hand each class holds its weapon and off-hand in; `null` is not drawn (the ranger's quiver). */
export const HANDS: Record<ClassId, { weapon: "right" | "left"; offhand: "right" | "left" | null }> = {
  Knight: { weapon: "right", offhand: "left" },
  Barbarian: { weapon: "right", offhand: "left" },
  Rogue: { weapon: "right", offhand: "left" },
  Ranger: { weapon: "left", offhand: null },
  Engineer: { weapon: "right", offhand: "left" },
  Mage: { weapon: "right", offhand: "left" },
  Druid: { weapon: "right", offhand: "left" },
};

/** The models each monster holds, by manifest name. */
export const MONSTER_LOADOUT: Record<MonsterKind, { right?: string; left?: string }> = {
  SkeletonMinion: { right: "Skeleton_Blade" },
  SkeletonRogue: { right: "Skeleton_Dagger", left: "Skeleton_Dagger" },
  SkeletonWarrior: { right: "Skeleton_Axe", left: "Skeleton_Shield_Small_A" },
  SkeletonMage: { right: "Skeleton_Staff" },
  Necromancer: { right: "Skeleton_Staff" },
  SkeletonGolem: { right: "Skeleton_Golem_Axe_Large" },
  OrcRaider: { right: "Orc_Axe" },
  OrcBrute: { right: "Orc_Axe_Large" },
  PlantWarrior: { right: "PlantWarrior_Spear", left: "PlantWarrior_Shield" },
  Werewolf: {},
  BlackKnight: { right: "BlackKnight_Sword_Large", left: "BlackKnight_Shield_Large" },
};
