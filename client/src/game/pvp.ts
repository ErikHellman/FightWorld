import type { PvpRules } from "../protocol/PvpRules";

/** Mirrors `may_fight` in crates/game/src/pvp.rs: whether two players of these levels may hurt each other. */
export function mayFight(rules: PvpRules, a: number, b: number): boolean {
  return a >= rules.min_level && b >= rules.min_level && Math.abs(a - b) <= rules.max_gap;
}

/** What a player is told about fighting other players: on joining, and when their level crosses the line. */
export function shelterNotice(rules: PvpRules, level: number, before: number | null): string | null {
  const gap = rules.max_gap < 1000 ? ` Players more than ${rules.max_gap} levels apart cannot hurt each other.` : "";
  if (rules.min_level <= 1) return before === null && gap ? gap.trim() : null;
  if (before === null) {
    return level < rules.min_level
      ? `Other players cannot hurt you, nor you them, until level ${rules.min_level}. Monsters can.${gap}`
      : `Other players can attack you anywhere but the tavern.${gap}`;
  }
  if (before < rules.min_level && level >= rules.min_level) {
    return `You are level ${level}: other players can now attack you, and you them. The tavern is still safe.`;
  }
  return null;
}
