/** Every effect the cue tables can name; render/fx/recipes.ts says what each one looks like. */
export const FX_IDS = [
  // Swings and hits
  "swipe",
  "hit-blade",
  "hit-heavy",
  "hit-blunt",
  "hit-claw",
  "hit-block",
  "hit-pierce",
  "shield-flash",
  "block-raise",
  // Moving fast
  "dodge-dust",
  "dash-dust",
  // Class skills
  "whirlwind",
  "spin",
  "leap-crater",
  "war-cry",
  "dash-stab",
  "smoke",
  "power-shot",
  "trap-set",
  "trap-snap",
  "turret-pop",
  "field-repair",
  "blink",
  "frost-ring",
  "frost-hit",
  "bloom",
  // Monster specials
  "chill-ring",
  "slam",
  "stomp",
  "dark-whirl",
  // Projectiles
  "fire-explosion",
  "bomb-explosion",
  "roots-burst",
  "muzzle-smoke",
  "muzzle-flash",
  "arcane-flick",
  "fire-flick",
  "impact-arrow",
  "impact-pellet",
  "impact-arcane",
  "impact-fire",
  "impact-thorn",
  "impact-knife",
  // Life
  "heal",
  "level-up",
  "respawn",
  // Given off by statuses, one particle at a time
  "shimmer",
  "ember",
  "flake",
  "mote",
] as const;

export type FxId = (typeof FX_IDS)[number];
