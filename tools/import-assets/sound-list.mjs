// The sounds the game plays and the recordings each is made from; tools/import-assets/sounds.mjs reads this.
// Every id here must also be in client/src/audio/ids.ts (a client test compares sounds.json with it).
// A variant is [pack, file], or [pack, file, start, end] for one take (seconds) cut from a longer recording.
// `gain` (dB) trims a sound against the others after loudness matching; `loop` marks an ambience bed.

/** The CC0 packs, each unpacked into its own folder under the pack folder (see the README). */
export const PACKS = {
  kenneyRpg: { dir: "kenney_rpg-audio/Audio", name: "RPG Audio", author: "Kenney", url: "https://kenney.nl/assets/rpg-audio" },
  kenneyImpact: { dir: "kenney_impact-sounds/Audio", name: "Impact Sounds", author: "Kenney", url: "https://kenney.nl/assets/impact-sounds" },
  kenneyInterface: { dir: "kenney_interface-sounds/Audio", name: "Interface Sounds", author: "Kenney", url: "https://kenney.nl/assets/interface-sounds" },
  rpg80: { dir: "80-CC0-RPG-SFX", name: "80 CC0 RPG SFX", author: "rubberduck", url: "https://opengameart.org/content/80-cc0-rpg-sfx" },
  creature80: { dir: "80-CC0-creature-SFX", name: "80 CC0 creature SFX", author: "rubberduck", url: "https://opengameart.org/content/80-cc0-creature-sfx" },
  bang25: { dir: "25-CC0-bang-sfx", name: "25 CC0 bang / firework SFX", author: "rubberduck", url: "https://opengameart.org/content/25-cc0-bang-firework-sfx" },
  water40: { dir: "water-splash-slime-sfx", name: "40 CC0 water / splash / slime SFX", author: "rubberduck", url: "https://opengameart.org/content/40-cc0-water-splash-slime-sfx" },
  rpgPack: { dir: "rpg_sound_pack/RPG Sound Pack", name: "RPG Sound Pack", author: "artisticdude", url: "https://opengameart.org/content/rpg-sound-pack" },
  swishes: { dir: "swishes/swishes", name: "Swishes Sound Pack", author: "artisticdude", url: "https://opengameart.org/content/swishes-sound-pack" },
  magic: { dir: "magic-spell-sfx", name: "Magic Spell SFX", author: "JaggedStone", url: "https://opengameart.org/content/magic-spell-sfx" },
  medieval: {
    dir: "medieval-weapon-textures",
    name: "Medieval Sound Effects - Weapon Textures",
    author: "Ben Jaszczak and Brian Nelson",
    url: "https://opengameart.org/content/medieval-sound-effects-weapon-textures",
  },
  forest: { dir: "ambience", name: "Forest Ambience", author: "TinyWorlds", url: "https://opengameart.org/content/forest-ambience" },
  crickets: { dir: "ambience", name: "Crickets Ambient Noise - loopable", author: "Wolfgang_ (Ted Kerr)", url: "https://opengameart.org/content/crickets-ambient-noise-loopable" },
  rain: { dir: "Rain (loopable)", name: "Rain (loopable)", author: "Ylmir", url: "https://opengameart.org/content/rain-loopable" },
  fire: { dir: "ambience", name: "Fireplace Sound loop", author: "PagDev", url: "https://opengameart.org/content/fireplace-sound-loop" },
  busyRoom: {
    dir: ".",
    name: "Busy Room Ambience / Small crowd / People talking in background",
    author: "Breviceps",
    url: "https://freesound.org/people/Breviceps/sounds/457043/",
  },
};

/** Variants [pack, file] for each number put in place of the # in `pattern`. */
const each = (pack, pattern, numbers) => numbers.map((n) => [pack, pattern.replace("#", String(n))]);

export const SOUNDS = {
  // Swings, dashes and throws
  "swing.blade": {
    variants: [
      ["medieval", "Katana Swing.wav", 0.31, 0.61],
      ["medieval", "Katana Swing.wav", 5.72, 6.02],
      ["medieval", "Katana Swing.wav", 7.91, 8.2],
      ["medieval", "Seax Swing.wav", 3.21, 3.53],
    ],
  },
  "swing.light": {
    variants: [
      ["medieval", "Dagger Swing.wav", 1.0, 1.21],
      ["medieval", "Dagger Swing.wav", 1.54, 1.75],
      ["medieval", "Dagger Swing.wav", 2.17, 2.38],
      ["medieval", "Dagger Swing.wav", 2.6, 2.82],
    ],
  },
  "swing.heavy": {
    variants: [
      ["medieval", "Axe Swing.wav", 1.56, 1.88],
      ["medieval", "Axe Swing.wav", 2.48, 2.72],
      ["medieval", "Axe Swing.wav", 5.18, 5.44],
      ["medieval", "Axe Swing.wav", 5.93, 6.26],
    ],
  },
  "swing.whirl": { variants: each("swishes", "swish-#.wav", [3, 7, 9]) },
  dash: { variants: each("swishes", "swish-#.wav", [2, 5, 8]) },
  throw: { variants: each("swishes", "swish-#.wav", [10, 12, 13]), gain: -4 },
  dodge: { variants: each("kenneyRpg", "#.ogg", ["cloth2", "cloth4", "clothBelt", "clothBelt2"]), gain: -3 },
  // Shots and casts
  "bow.draw": {
    variants: [
      ["medieval", "Scythian Recurve Draw.wav", 10.61, 10.93],
      ["medieval", "Scythian Recurve Draw.wav", 26.96, 27.18],
      ["medieval", "Scythian Recurve Draw.wav", 36.91, 37.23],
    ],
    gain: -4,
  },
  "bow.shoot": {
    variants: [
      ["medieval", "English Longbow Shoot.wav", 0.09, 0.23],
      ["medieval", "English Longbow Shoot.wav", 1.24, 1.51],
      ["medieval", "Scythian Recurve Shoot.wav", 0.2, 0.58],
      ["medieval", "Scythian Recurve Shoot.wav", 3.39, 3.56],
    ],
  },
  "gun.shoot": { variants: each("bang25", "shot_0#.ogg", [1, 2, 3]), gain: -2 },
  "turret.shoot": {
    variants: [
      ["medieval", "Crossbow Shoot.wav", 0.31, 0.52],
      ["medieval", "Crossbow Shoot.wav", 0.83, 1.03],
      ["medieval", "Crossbow Shoot.wav", 1.92, 2.15],
      ["medieval", "Crossbow Shoot.wav", 2.48, 2.74],
    ],
    gain: -3,
  },
  "cast.arcane": { variants: [["rpg80", "spell_01.ogg"], ["rpg80", "spell_02.ogg"], ["rpgPack", "battle/magic1.wav"]] },
  "cast.fire": { variants: each("rpg80", "spell_fire_0#.ogg", [1, 2, 6]) },
  "cast.thorn": { variants: each("creature80", "spit_0#.ogg", [1, 2, 3]), gain: -3 },
  "cast.charge": { variants: each("magic", "magical_#.ogg", [2, 5]), gain: -6 },
  blink: { variants: [["magic", "magical_6_0.ogg"]], gain: -3 },
  heal: { variants: [["magic", "magical_1_0.ogg"]], gain: -4 },
  repair: {
    variants: [["kenneyImpact", "impactMetal_light_000.ogg"], ["kenneyImpact", "impactMetal_light_002.ogg"], ["kenneyRpg", "metalClick.ogg"]],
    gain: -4,
  },
  "block.raise": { variants: each("rpgPack", "inventory/#.wav", ["armor-light", "chainmail1"]) },
  warcry: { variants: each("creature80", "#.ogg", ["grunt_01", "grunt_03", "roar_02"]) },
  puff: { variants: each("kenneyImpact", "impactSoft_heavy_00#.ogg", [0, 2]) },
  "deploy.turret": { variants: each("kenneyRpg", "metalPot#.ogg", [2, 3]), gain: -4 },
  "deploy.trap": { variants: each("kenneyRpg", "#.ogg", ["metalLatch", "metalClick"]) },
  // Impacts, landings and bursts
  "hit.blade": { variants: [...each("rpg80", "blade_0#.ogg", [1, 2, 3]), ["kenneyRpg", "knifeSlice2.ogg"]] },
  "hit.blunt": { variants: each("kenneyImpact", "impactPunch_medium_00#.ogg", [0, 1, 2, 3]) },
  "hit.heavy": { variants: each("kenneyImpact", "impactPunch_heavy_00#.ogg", [0, 1, 2, 3]) },
  "hit.arrow": { variants: each("kenneyImpact", "impactSoft_medium_00#.ogg", [0, 1, 2, 3]) },
  "hit.magic": { variants: each("kenneyImpact", "impactGlass_light_00#.ogg", [0, 1, 2, 3]), gain: -3 },
  "hit.fire": { variants: each("rpg80", "spell_fire_0#.ogg", [4, 7]) },
  "hit.frost": { variants: each("kenneyImpact", "impactGlass_medium_00#.ogg", [0, 1, 2]) },
  "hit.blocked": { variants: each("kenneyImpact", "impactPlate_medium_00#.ogg", [0, 1, 2, 3]) },
  "land.thunk": { variants: each("kenneyImpact", "impactWood_light_00#.ogg", [0, 1, 2]), gain: -6 },
  "land.pellet": { variants: each("kenneyImpact", "impactGeneric_light_00#.ogg", [0, 1, 2]), gain: -6 },
  explode: { variants: each("bang25", "bang_0#.ogg", [1, 4, 7, 9]) },
  slam: { variants: each("bang25", "cannon_0#.ogg", [1, 2, 5]) },
  "frost.burst": { variants: each("kenneyImpact", "impactGlass_heavy_00#.ogg", [0, 1, 2, 3]) },
  roots: { variants: each("kenneyRpg", "creak#.ogg", [1, 2, 3]) },
  "trap.snap": { variants: each("rpg80", "#.ogg", ["lock_01", "lock_02", "chain_01"]) },
  // Life and death
  daze: { variants: each("kenneyImpact", "impactBell_heavy_00#.ogg", [0, 1, 2]), gain: -8 },
  fall: { variants: each("kenneyImpact", "impactSoft_heavy_00#.ogg", [1, 3, 4]) },
  respawn: { variants: [["magic", "magical_4.ogg"]], gain: -4 },
  levelup: { variants: each("magic", "magical_#.ogg", ["7_0", 3]) },
  // Monster voices: aggro, attack and death for each voice in client/src/feel/sounds.ts
  "voice.skeleton.aggro": { variants: each("rpgPack", "NPC/shade/shade#.wav", [1, 3, 5]), gain: -2 },
  "voice.skeleton.attack": { variants: each("rpgPack", "NPC/shade/shade#.wav", [2, 4, 14]), gain: -4 },
  "voice.skeleton.death": { variants: each("rpg80", "stones_0#.ogg", [1, 3]) },
  "voice.necro.aggro": { variants: each("rpgPack", "NPC/shade/shade#.wav", [6, 7]), gain: -2 },
  "voice.necro.attack": { variants: each("rpgPack", "NPC/shade/shade#.wav", [10, 11]), gain: -4 },
  "voice.necro.death": { variants: each("rpgPack", "NPC/shade/shade#.wav", [8, 9]) },
  "voice.golem.aggro": { variants: each("rpgPack", "NPC/giant/giant#.wav", [2, 5]) },
  "voice.golem.attack": { variants: each("rpgPack", "NPC/giant/giant#.wav", [1, 3, 4]), gain: -2 },
  "voice.golem.death": { variants: each("rpg80", "creature_#.ogg", ["die_01", "roar_03"]) },
  "voice.orc.aggro": { variants: each("rpgPack", "NPC/ogre/ogre#.wav", [2, 3]) },
  "voice.orc.attack": { variants: each("rpgPack", "NPC/ogre/ogre#.wav", [1, 4, 5]), gain: -2 },
  "voice.orc.death": { variants: each("rpgPack", "NPC/gutteral beast/mnstr#.wav", [5, 14]) },
  "voice.plant.aggro": { variants: each("creature80", "weird_0#.ogg", [1, 5]) },
  "voice.plant.attack": { variants: each("creature80", "misc_0#.ogg", [5, 9]), gain: -2 },
  "voice.plant.death": { variants: [["creature80", "burble_02.ogg"], ["rpg80", "creature_slime_02.ogg"]] },
  "voice.wolf.aggro": { variants: [["creature80", "howl.ogg"], ["rpgPack", "NPC/misc/wolfman.wav"]] },
  "voice.wolf.attack": { variants: each("creature80", "barking_0#.ogg", [1, 2]), gain: -2 },
  "voice.wolf.death": { variants: each("rpg80", "creature_hurt_0#.ogg", [1, 2]) },
  "voice.dark.aggro": { variants: each("rpgPack", "NPC/gutteral beast/mnstr#.wav", [9, 11]) },
  "voice.dark.attack": { variants: each("rpgPack", "NPC/gutteral beast/mnstr#.wav", [4, 6, 7]), gain: -2 },
  "voice.dark.death": { variants: each("rpg80", "creature_roar_0#.ogg", [1, 2]) },
  // Footsteps
  "step.grass": { variants: each("kenneyImpact", "footstep_grass_00#.ogg", [0, 1, 2, 3]), gain: -9 },
  "step.stone": { variants: each("kenneyImpact", "footstep_concrete_00#.ogg", [0, 1, 2, 3]), gain: -9 },
  "step.wood": { variants: each("kenneyImpact", "footstep_wood_00#.ogg", [0, 1, 2, 3]), gain: -12 },
  "step.water": { variants: each("water40", "splash_#.ogg", ["06", "09", 10, 15]), gain: -11 },
  // Interface
  "ui.click": { variants: each("kenneyInterface", "click_00#.ogg", [1, 2]) },
  "ui.open": { variants: each("kenneyInterface", "open_00#.ogg", [1, 2]), gain: -6 },
  "ui.close": { variants: each("kenneyInterface", "close_00#.ogg", [1, 2]), gain: -6 },
  "ui.toggle": { variants: each("kenneyInterface", "toggle_00#.ogg", [1, 2]), gain: -6 },
  "ui.equip": { variants: each("rpgPack", "inventory/#.wav", ["chainmail2", "cloth-heavy", "metal-small1"]), gain: -4 },
  "ui.pickup": { variants: [["rpg80", "item_misc_01.ogg"], ["rpg80", "item_misc_02.ogg"], ["kenneyRpg", "handleSmallLeather.ogg"]], gain: -4 },
  "ui.drop": { variants: each("kenneyRpg", "#.ogg", ["dropLeather", "handleSmallLeather2"]), gain: -4 },
  "ui.coins": { variants: [...each("rpg80", "item_coins_0#.ogg", [1, 2, 3]), ["kenneyRpg", "handleCoins2.ogg"]], gain: -2 },
  "ui.chat": { variants: each("kenneyInterface", "pluck_00#.ogg", [1, 2]), gain: -2 },
  "ui.drink": { variants: each("rpgPack", "inventory/#.wav", ["bottle", "bubble"]), gain: -4 },
  // Ambience beds: long recordings the client loops, crossfading each copy into the next
  "amb.day": { variants: [["forest", "Forest_Ambience.mp3"]], loop: true },
  "amb.night": { variants: [["crickets", "crickets.mp3"]], loop: true, gain: -3 },
  "amb.rain": { variants: [["rain", "3.ogg"]], loop: true, gain: -2 },
  "amb.tavern": {
    variants: [["busyRoom", "457043__breviceps__busy-room-ambience-small-crowd-people-talking-in-background.wav"]],
    loop: true,
    gain: -2,
  },
  "amb.fire": { variants: [["fire", "fire.wav"]], loop: true },
};
