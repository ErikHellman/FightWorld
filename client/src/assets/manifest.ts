import type { ClassId } from "../protocol/ClassId";

/** client/public/assets/manifest.json, written by tools/import-assets/import.mjs. */
export interface Manifest {
  characters: Record<ClassId, string>;
  /** Alternate colour schemes 1-3 for each class; scheme 0 is the texture inside the model. */
  character_textures: Record<ClassId, string[]>;
  animations: string[];
  models: Record<string, string>;
}
