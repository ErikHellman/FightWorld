/**
 * Every sound the game plays. tools/import-assets/sound-list.mjs says which recordings make each,
 * and the import writes them to client/public/assets/sounds/sounds.json; a test keeps the two in step.
 */
export const SOUND_IDS = [
  // Swings, dashes and throws
  "swing.blade",
  "swing.light",
  "swing.heavy",
  "swing.whirl",
  "dash",
  "throw",
  "dodge",
  // Shots and casts
  "bow.draw",
  "bow.shoot",
  "gun.shoot",
  "turret.shoot",
  "cast.arcane",
  "cast.fire",
  "cast.thorn",
  "cast.charge",
  "blink",
  "heal",
  "repair",
  "block.raise",
  "warcry",
  "puff",
  "deploy.turret",
  "deploy.trap",
  // Impacts, landings and bursts
  "hit.blade",
  "hit.blunt",
  "hit.heavy",
  "hit.arrow",
  "hit.magic",
  "hit.fire",
  "hit.frost",
  "hit.blocked",
  "land.thunk",
  "land.pellet",
  "explode",
  "slam",
  "frost.burst",
  "roots",
  "trap.snap",
  // Life and death
  "daze",
  "fall",
  "respawn",
  "levelup",
  // Monster voices
  "voice.skeleton.aggro",
  "voice.skeleton.attack",
  "voice.skeleton.death",
  "voice.necro.aggro",
  "voice.necro.attack",
  "voice.necro.death",
  "voice.golem.aggro",
  "voice.golem.attack",
  "voice.golem.death",
  "voice.orc.aggro",
  "voice.orc.attack",
  "voice.orc.death",
  "voice.plant.aggro",
  "voice.plant.attack",
  "voice.plant.death",
  "voice.wolf.aggro",
  "voice.wolf.attack",
  "voice.wolf.death",
  "voice.dark.aggro",
  "voice.dark.attack",
  "voice.dark.death",
  // Footsteps
  "step.grass",
  "step.stone",
  "step.wood",
  "step.water",
  // Interface
  "ui.click",
  "ui.open",
  "ui.close",
  "ui.toggle",
  "ui.equip",
  "ui.pickup",
  "ui.drop",
  "ui.coins",
  "ui.chat",
  "ui.drink",
  // Ambience beds
  "amb.day",
  "amb.night",
  "amb.rain",
  "amb.tavern",
  "amb.fire",
] as const;

export type SoundId = (typeof SOUND_IDS)[number];

export type Bus = "effects" | "ambience" | "interface";

/** Ambience ids start with "amb.", interface ids with "ui."; everything else is an effect. */
export function busOf(id: SoundId): Bus {
  if (id.startsWith("amb.")) return "ambience";
  if (id.startsWith("ui.")) return "interface";
  return "effects";
}
