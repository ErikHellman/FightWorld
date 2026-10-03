import type { ClassId } from "../protocol/ClassId";
import type { MonsterKind } from "../protocol/MonsterKind";

export interface MonsterAsset {
  model: string;
  rig: "medium" | "large";
  /** For models that ship without their texture. */
  texture?: string;
}

/** client/public/assets/manifest.json, written by tools/import-assets/import.mjs. */
export interface Manifest {
  characters: Record<ClassId, string>;
  /** Alternate colour schemes 1-3 for each class; scheme 0 is the texture inside the model. */
  character_textures: Record<ClassId, string[]>;
  animations: string[];
  /** Rig_Large clips, for the large monsters. */
  large_animations: string[];
  models: Record<string, string>;
  monsters: Record<MonsterKind, MonsterAsset>;
  /** Scenery characters by name, all on the medium rig. */
  npcs: Record<string, string>;
}
