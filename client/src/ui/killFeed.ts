import type { EntityInfo } from "../protocol/EntityInfo";
import type { MonsterKind } from "../protocol/MonsterKind";

/** Monsters whose fall is news; there is one of each, so they take "the". */
const BOSSES: MonsterKind[] = ["Necromancer", "SkeletonGolem", "BlackKnight"];
const MAX_LINES = 5;

/** A monster as it reads in a sentence: "the Black Knight", "an Orc Brute". */
function named(info: EntityInfo): string {
  if (info.body.type === "Player") return info.name;
  if (BOSSES.includes(info.body.kind)) return `the ${info.name}`;
  return `${/^[aeiou]/i.test(info.name) ? "an" : "a"} ${info.name}`;
}

/**
 * What the kill feed says of a death, or null when it is not news: every player's death is,
 * and so is a boss brought down by a player.
 */
export function killLine(victim: EntityInfo, killer: EntityInfo | null): string | null {
  if (victim.body.type === "Player") {
    return killer ? `${victim.name} was slain by ${named(killer)}` : `${victim.name} died`;
  }
  if (killer?.body.type === "Player" && BOSSES.includes(victim.body.kind)) {
    return `${killer.name} slew ${named(victim)}`;
  }
  return null;
}

export interface KillFeed {
  add(line: string): void;
  dispose(): void;
}

/** The latest deaths, at the top right; each line fades away by itself. */
export function createKillFeed(root: HTMLElement): KillFeed {
  const box = document.createElement("div");
  box.className = "kill-feed";
  root.append(box);
  return {
    add: (line) => {
      const el = document.createElement("div");
      el.textContent = line;
      el.addEventListener("animationend", () => el.remove());
      box.append(el);
      while (box.childElementCount > MAX_LINES) box.firstElementChild?.remove();
    },
    dispose: () => box.remove(),
  };
}
