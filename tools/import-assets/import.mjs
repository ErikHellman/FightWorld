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

const HEXAGON = "KayKit Medieval Hexagon Pack 1.0.1";
// The game is always summer: every hexagon model gets the summer palette.
const SUMMER = { "hexagons_medieval.png": `${HEXAGON}/Textures/hexagons_medieval_Summer.png` };

// World models. Names must match crates/game/src/models.rs (a Rust test checks the manifest).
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
  { pack: "hexagon", dir: `${HEXAGON}/Assets/gltf/buildings/neutral`, textures: SUMMER, names: ["building_grain"] },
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
      "shotgun",
      "staff",
      "spellbook_open",
      "druid_staff",
      "turret_base",
    ],
  },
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
  models,
};
writeFileSync(join(OUT, "manifest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`Copied ${files.size} files (${(bytes / 1e6).toFixed(1)} MB) to ${OUT}`);
