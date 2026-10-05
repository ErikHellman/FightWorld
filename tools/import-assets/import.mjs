// Copies the KayKit files the game uses into client/public/assets.
// Usage: node tools/import-assets/import.mjs   (KAYKIT_DIR overrides the source)
import { copyFileSync, existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const KAYKIT = process.env.KAYKIT_DIR ?? "/Users/hellman/Documents/The Complete KayKit Collection v7";
const OUT = resolve(dirname(fileURLToPath(import.meta.url)), "../../client/public/assets");

const CLASSES = ["Knight", "Barbarian", "Rogue", "Ranger", "Engineer", "Mage", "Druid"];
const ANIMATIONS = [
  "Rig_Medium_General",
  "Rig_Medium_MovementBasic",
  "Rig_Medium_MovementAdvanced",
  "Rig_Medium_CombatMelee",
  "Rig_Medium_CombatRanged",
];

const LARGE_ANIMATIONS = ["Rig_Large_General", "Rig_Large_MovementBasic", "Rig_Large_CombatMelee"];

const SKELETONS = "KayKit Skeletons 1.1";
const SERIES_4 = "KayKit Mystery Monthly Series 4 (1.1)";
const SERIES_5 = "KayKit Mystery Monthly Series 5 (1.1)";
const SERIES_6 = "KayKit Mystery Monthly Series 6 (1.1)";
const ORC_RAIDER = `${SERIES_4}/1 - July 2023 - Orc Raider`;
const ORC_BRUTE = `${SERIES_6}/2 - August 2025 - Orc Brute`;
const PLANT_WARRIOR = `${SERIES_6}/5 - November 2025 - Plant Warrior`;
const BLACK_KNIGHT = `${SERIES_5}/3 - September 2024 - Black Knight`;
const FARMERS = `${SERIES_6}/12 - June 2026 - Farmers`;
// Characters that are only scenery: drawn by the client, animated with the medium rig's idle.
const NPCS = { Innkeeper: `${FARMERS}/characters/Farmer_A.glb` };

// Monster models by MonsterKind (crates/protocol); a Rust test checks the manifest has them all.
// Large-rig models are animated with the Rig_Large clips.
const MONSTERS = {
  SkeletonMinion: { model: `${SKELETONS}/characters/gltf/Skeleton_Minion.glb`, rig: "medium" },
  SkeletonRogue: { model: `${SKELETONS}/characters/gltf/Skeleton_Rogue.glb`, rig: "medium" },
  SkeletonWarrior: { model: `${SKELETONS}/characters/gltf/Skeleton_Warrior.glb`, rig: "medium" },
  SkeletonMage: { model: `${SKELETONS}/characters/gltf/Skeleton_Mage.glb`, rig: "medium" },
  Necromancer: { model: `${SKELETONS}/characters/gltf/Necromancer.glb`, rig: "medium" },
  SkeletonGolem: { model: `${SKELETONS}/characters/gltf/Skeleton_Golem.glb`, rig: "large" },
  // The Orc Raider model comes without its texture.
  OrcRaider: {
    model: `${ORC_RAIDER}/character/OrcRaider.glb`,
    rig: "medium",
    texture: `${ORC_RAIDER}/textures/orc_texture_A.png`,
  },
  OrcBrute: { model: `${ORC_BRUTE}/characters/OrcBrute.glb`, rig: "large" },
  PlantWarrior: { model: `${PLANT_WARRIOR}/characters/PlantWarrior.glb`, rig: "medium" },
  Werewolf: { model: `${SERIES_4}/4 - October 2023 - Werewolf/characters/gltf/Werewolf_Wolf.glb`, rig: "medium" },
  BlackKnight: { model: `${BLACK_KNIGHT}/characters/BlackKnight.glb`, rig: "large" },
};

const HEXAGON = "KayKit Medieval Hexagon Pack 1.0.1";
// The game is always summer: every hexagon model gets the summer palette.
const SUMMER = { "hexagons_medieval.png": `${HEXAGON}/Textures/hexagons_medieval_Summer.png` };

// World models and item models. Names must match crates/game/src/models.rs and items/defs.rs (Rust tests check the manifest).
const MODEL_SOURCES = [
  {
    pack: "hexagon",
    dir: `${HEXAGON}/Assets/gltf/buildings/blue`,
    textures: SUMMER,
    names: [
      "building_tavern_blue",
      "building_home_A_blue",
      "building_home_B_blue",
      "building_windmill_blue",
      "building_watermill_blue",
      "building_church_blue",
      "building_shrine_blue",
      "building_blacksmith_blue",
      "building_market_blue",
      "building_well_blue",
      "building_watchtower_blue",
    ],
  },
  { pack: "hexagon", dir: `${HEXAGON}/Assets/gltf/buildings/neutral`, textures: SUMMER, names: ["building_grain", "building_bridge_A"] },
  {
    pack: "hexagon",
    dir: `${HEXAGON}/Assets/gltf/decoration/props`,
    textures: SUMMER,
    names: ["haybale", "wheelbarrow", "barrel", "crate_A_big", "trough"],
  },
  {
    pack: "halloween",
    dir: "KayKit Halloween Bits 1.0/Assets/gltf",
    names: ["crypt", "grave_A", "grave_B", "gravestone", "scarecrow"],
  },
  {
    pack: "forest",
    dir: "KayKit Forest Nature Pack 1.0/Assets/gltf/Color1",
    names: [
      "Tree_1_A_Color1",
      "Tree_2_A_Color1",
      "Tree_3_A_Color1",
      "Tree_4_A_Color1",
      "Tree_5_A_Color1",
      "Tree_7_A_Color1",
      "Bush_2_A_Color1",
      "Bush_4_A_Color1",
      "Rock_1_A_Color1",
      "Rock_3_A_Color1",
      "Grass_1_A_Color1",
      "Grass_2_A_Color1",
    ],
  },
  { pack: "mixed", dir: "KayKit Mixed Bag 1/Assets/gltf", names: ["flax_flower_A", "flax_flower_B"] },
  {
    pack: "adventurers",
    dir: "KayKit Adventurers 2.0/Assets/gltf",
    names: [
      "sword_1handed",
      "shield_round",
      "axe_1handed",
      "dagger",
      "bow_withString",
      "arrow_bow",
      "shotgun",
      "staff",
      "spellbook_open",
      "druid_staff",
      "turret_base",
      "shield_square",
      "shield_spikes",
      "smokebomb",
      "quiver",
      "engineer_Wrench",
      "spellbook_closed",
      "potion_small_red",
      "potion_medium_red",
      "potion_large_red",
      "potion_huge_red",
      "potion_small_blue",
      "potion_medium_blue",
      "potion_large_blue",
      "potion_huge_blue",
      "potion_small_green",
      "potion_medium_green",
      "potion_large_green",
    ],
  },
  {
    pack: "weapons",
    dir: "KayKit Fantasy Weapons Bits 1.0/Assets/gltf",
    names: [
      "sword_A",
      "sword_E",
      "axe_A",
      "axe_B",
      "axe_C",
      "axe_D",
      "dagger_A",
      "dagger_C",
      "bow_A_withString",
      "bow_C_withString",
      "hammer_A",
      "hammer_B",
      "staff_A",
      "staff_B",
      "staff_C",
      "staff_D",
    ],
  },
  {
    pack: "resources",
    dir: "KayKit Resource Bits 1.0/Assets/gltf",
    names: ["Copper_Bar", "Silver_Bar", "Gold_Bar", "Gem_Small", "Gem_Medium", "Gem_Large"],
  },
  {
    pack: "dungeon",
    dir: "KayKit Dungeon Pack 1.1/Assets/gltf",
    names: [
      "key",
      "key_gold",
      "coin",
      "coin_stack_small",
      "coin_stack_medium",
      "coin_stack_large",
      "floor_wood_large",
      "wall",
      "wall_doorway",
      "wall_window_closed",
      "wall_inset_shelves_decoratedA",
      "pillar",
      "bar_straight_A",
      "keg",
      "barrel_large",
      "table_round_medium",
      "stool_round",
      "candle_lit",
      "bottle_A_brown",
      "torch_mounted",
    ],
  },
  {
    pack: "skeletons",
    dir: `${SKELETONS}/assets/gltf`,
    names: [
      "Skeleton_Blade",
      "Skeleton_Dagger",
      "Skeleton_Axe",
      "Skeleton_Shield_Small_A",
      "Skeleton_Staff",
      "Skeleton_Golem_Axe_Large",
    ],
  },
  { pack: "orcs", dir: `${ORC_BRUTE}/assets/gltf`, names: ["Orc_Axe", "Orc_Axe_Large"] },
  { pack: "plants", dir: `${PLANT_WARRIOR}/assets/gltf`, names: ["PlantWarrior_Spear", "PlantWarrior_Shield"] },
  { pack: "blackknight", dir: `${BLACK_KNIGHT}/assets/gltf`, names: ["BlackKnight_Sword_Large", "BlackKnight_Shield_Large"] },
];

/** Every copy as { from (relative to KAYKIT), to (relative to OUT) }; later entries overwrite earlier ones. */
const files = new Map();
const add = (from, to) => files.set(to, from);

for (const c of CLASSES) add(`KayKit Adventurers 2.0/Characters/gltf/${c}.glb`, `characters/${c}.glb`);
const TEXTURE_VARIANTS = ["A", "B", "C"];
const characterTextures = {};
for (const c of CLASSES) {
  characterTextures[c] = TEXTURE_VARIANTS.map((v) => {
    const file = `${c.toLowerCase()}_texture_alt_${v}.png`;
    add(`KayKit Adventurers 2.0/Textures/${file}`, `characters/${file}`);
    return `characters/${file}`;
  });
}
for (const a of ANIMATIONS) {
  add(`KayKit Character Animations 1.1/Animations/gltf/Rig_Medium/${a}.glb`, `animations/${a}.glb`);
}
for (const a of LARGE_ANIMATIONS) {
  add(`KayKit Character Animations 1.1/Animations/gltf/Rig_Large/${a}.glb`, `animations/${a}.glb`);
}
const monsters = {};
for (const [kind, m] of Object.entries(MONSTERS)) {
  add(m.model, `monsters/${kind}.glb`);
  monsters[kind] = { model: `monsters/${kind}.glb`, rig: m.rig };
  if (m.texture) {
    const file = m.texture.split("/").pop();
    add(m.texture, `monsters/${file}`);
    monsters[kind].texture = `monsters/${file}`;
  }
}
const npcs = {};
for (const [name, model] of Object.entries(NPCS)) {
  add(model, `npcs/${name}.glb`);
  npcs[name] = `npcs/${name}.glb`;
}

const models = {};
const missing = [];
for (const source of MODEL_SOURCES) {
  for (const name of source.names) {
    const gltfPath = `${source.dir}/${name}.gltf`;
    if (!existsSync(join(KAYKIT, gltfPath))) {
      missing.push(gltfPath);
      continue;
    }
    const gltf = JSON.parse(readFileSync(join(KAYKIT, gltfPath), "utf8"));
    add(gltfPath, `models/${source.pack}/${name}.gltf`);
    for (const buffer of gltf.buffers ?? []) add(`${source.dir}/${buffer.uri}`, `models/${source.pack}/${buffer.uri}`);
    for (const image of gltf.images ?? []) {
      add(source.textures?.[image.uri] ?? `${source.dir}/${image.uri}`, `models/${source.pack}/${image.uri}`);
    }
    models[name] = `models/${source.pack}/${name}.gltf`;
  }
}

for (const from of files.values()) if (!existsSync(join(KAYKIT, from))) missing.push(from);
if (missing.length > 0) {
  console.error(`Missing in ${KAYKIT}:\n${missing.map((f) => `  ${f}`).join("\n")}`);
  process.exit(1);
}

let bytes = 0;
for (const [to, from] of files) {
  const dest = join(OUT, to);
  mkdirSync(dirname(dest), { recursive: true });
  copyFileSync(join(KAYKIT, from), dest);
  bytes += statSync(dest).size;
}

const manifest = {
  license: "KayKit assets by Kay Lousberg (www.kaylousberg.com), CC0",
  characters: Object.fromEntries(CLASSES.map((c) => [c, `characters/${c}.glb`])),
  character_textures: characterTextures,
  animations: ANIMATIONS.map((a) => `animations/${a}.glb`),
  large_animations: LARGE_ANIMATIONS.map((a) => `animations/${a}.glb`),
  models,
  monsters,
  npcs,
};
writeFileSync(join(OUT, "manifest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`Copied ${files.size} files (${(bytes / 1e6).toFixed(1)} MB) to ${OUT}`);
