import type { ClassId } from "../protocol/ClassId";
import type { MonsterKind } from "../protocol/MonsterKind";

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
