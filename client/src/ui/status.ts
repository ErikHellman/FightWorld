// Mirrors the FLAG_* constants in crates/protocol/src/lib.rs.
export const FLAG = {
  dead: 1,
  stunned: 2,
  protected: 4,
  blocking: 8,
  enraged: 16,
  rooted: 32,
  stealth: 64,
  slowed: 128,
  staggered: 256,
  regen: 512,
} as const;

const LABELS: [number, string][] = [
  [FLAG.stunned, "Stunned"],
  [FLAG.staggered, "Staggered"],
  [FLAG.protected, "Protected"],
  [FLAG.blocking, "Blocking"],
  [FLAG.enraged, "Enraged"],
  [FLAG.rooted, "Rooted"],
  [FLAG.slowed, "Slowed"],
  [FLAG.regen, "Healing"],
  [FLAG.stealth, "Hidden"],
];

/** What a nameplate says about an entity's condition; empty for nothing special or dead. */
export function statusLabel(flags: number): string {
  if (flags & FLAG.dead) return "";
  return LABELS.filter(([flag]) => flags & flag)
    .map(([, label]) => label)
    .join(" · ");
}

/** The text on a nameplate, level first: "Lv 8 Skeleton Minion". */
export function plateName(name: string, level: number): string {
  return `Lv ${level} ${name}`;
}
