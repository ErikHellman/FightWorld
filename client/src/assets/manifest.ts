import type { ClassId } from "../protocol/ClassId";

/** client/public/assets/manifest.json, written by tools/import-assets/import.mjs. */
export interface Manifest {
  characters: Record<ClassId, string>;
  animations: string[];
  models: Record<string, string>;
}
