import type { CryptData } from "../protocol/CryptData";
import type { TavernData } from "../protocol/TavernData";
import type { ZoneInfo } from "../protocol/ZoneInfo";
import type { ZoneKind } from "../protocol/ZoneKind";
import { cryptRoom } from "../world/crypt";
import { inRoom } from "../world/tavern";
import type { AreaId } from "./song";

// Mirrors WILDS_INNER and FOREST_EDGE_DEPTH in crates/game/src/monsters/spawn.rs. Keep them in step.
/** The wilds start this far from the village centre... */
export const WILDS_INNER = 70;
/** ...and the forest edge this far inside the world's edge. */
export const FOREST_EDGE_DEPTH = 40;
/** Seconds inside a new area before its song takes over. */
export const DWELL_SECONDS = 3;

/** The parts of the world data the areas need; a `WorldData` fits. */
export interface AreaMap {
  radius: number;
  zones: ZoneInfo[];
  tavern: TavernData;
  crypt: CryptData;
}

const ZONE_AREAS: Record<ZoneKind, AreaId> = {
  Village: "village",
  Farm: "farm",
  Temple: "temple",
  Graveyard: "graveyard",
  Homestead: "meadow",
  Tower: "meadow",
};

/** The area at (x, z): the tavern, the Crypt (whose rooms play the graveyard's song), a zone, then by distance from the village the forest edge, the wilds or the meadow. */
export function areaAt(map: AreaMap, x: number, z: number): AreaId {
  if (inRoom(map.tavern, x, z)) return "tavern";
  if (cryptRoom(map.crypt, x, z) !== null) return "graveyard";
  for (const zone of map.zones) if (Math.hypot(x - zone.x, z - zone.z) <= zone.radius) return ZONE_AREAS[zone.kind];
  const village = map.zones.find((zone) => zone.kind === "Village");
  const distance = Math.hypot(x - (village?.x ?? 0), z - (village?.z ?? 0));
  if (distance >= map.radius - FOREST_EDGE_DEPTH) return "forestEdge";
  if (distance >= WILDS_INNER) return "wilds";
  return "meadow";
}

/** The area the music follows: a new one after DWELL_SECONDS in it, so a zone's rim does not flip the song; the tavern, or anything `immediate`, at once. */
export class AreaDwell {
  private settled: AreaId | null = null;
  private candidate: AreaId | null = null;
  private since = 0;

  /** `area` is where the player is now, at `now` seconds. */
  update(area: AreaId, now: number, immediate = false): AreaId {
    const settled = this.settled;
    if (settled === null || area === settled || immediate || area === "tavern" || settled === "tavern") {
      this.settled = area;
      this.candidate = null;
      return area;
    }
    if (area !== this.candidate) {
      this.candidate = area;
      this.since = now;
    }
    if (now - this.since >= DWELL_SECONDS) {
      this.settled = area;
      this.candidate = null;
      return area;
    }
    return settled;
  }
}
