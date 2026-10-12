import type { SettingsStore } from "../feel/settings";
import type { WorldInfo } from "../protocol/WorldInfo";

export const WORLD_KEY = "fightworld.world";

/** Whether a world takes no more newcomers. */
export function isFull(world: WorldInfo): boolean {
  return world.online >= world.capacity;
}

/** How a world reads in the lobby's list. */
export function worldLabel(world: WorldInfo): string {
  return isFull(world) ? `${world.name} (full)` : `${world.name} — ${world.online} online`;
}

/**
 * The world the lobby offers first: the one last played, unless it is full or gone; otherwise the
 * fullest that still has room, so players find each other. Null when every world is full.
 */
export function pickWorld(worlds: WorldInfo[], remembered: number | null): number | null {
  const open = worlds.filter((w) => !isFull(w));
  if (remembered !== null && open.some((w) => w.id === remembered)) return remembered;
  let best: WorldInfo | null = null;
  for (const w of open) if (!best || w.online > best.online) best = w;
  return best?.id ?? null;
}

/** The world this browser last entered, if it remembers one. */
export function rememberedWorld(store: SettingsStore | null): number | null {
  try {
    const saved = store?.getItem(WORLD_KEY);
    const id = saved == null ? NaN : Number(saved);
    return Number.isInteger(id) && id >= 0 ? id : null;
  } catch {
    return null;
  }
}

export function rememberWorld(store: SettingsStore | null, id: number): void {
  try {
    store?.setItem(WORLD_KEY, String(id));
  } catch {
    // A blocked store just forgets.
  }
}
