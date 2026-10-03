// Copies the KayKit files the game uses into client/public/assets.
// Usage: node tools/import-assets/import.mjs   (KAYKIT_DIR overrides the source)
import { copyFileSync, existsSync, mkdirSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const KAYKIT = process.env.KAYKIT_DIR ?? "/Users/hellman/Documents/The Complete KayKit Collection v7";
const OUT = resolve(dirname(fileURLToPath(import.meta.url)), "../../client/public/assets");

const CLASSES = ["Knight", "Barbarian", "Rogue", "Ranger", "Engineer", "Mage", "Druid"];
const ANIMATIONS = ["Rig_Medium_General", "Rig_Medium_MovementBasic"];

const files = [
  ...CLASSES.map((c) => ({
    from: `KayKit Adventurers 2.0/Characters/gltf/${c}.glb`,
    to: `characters/${c}.glb`,
  })),
  ...ANIMATIONS.map((a) => ({
    from: `KayKit Character Animations 1.1/Animations/gltf/Rig_Medium/${a}.glb`,
    to: `animations/${a}.glb`,
  })),
];

const missing = files.filter((f) => !existsSync(join(KAYKIT, f.from)));
if (missing.length > 0) {
  console.error(`Missing in ${KAYKIT}:\n${missing.map((f) => `  ${f.from}`).join("\n")}`);
  process.exit(1);
}

let bytes = 0;
for (const f of files) {
  const dest = join(OUT, f.to);
  mkdirSync(dirname(dest), { recursive: true });
  copyFileSync(join(KAYKIT, f.from), dest);
  bytes += statSync(dest).size;
}

const manifest = {
  license: "KayKit assets by Kay Lousberg (www.kaylousberg.com), CC0",
  characters: Object.fromEntries(CLASSES.map((c) => [c, `characters/${c}.glb`])),
  animations: ANIMATIONS.map((a) => `animations/${a}.glb`),
};
writeFileSync(join(OUT, "manifest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`Copied ${files.length} files (${(bytes / 1e6).toFixed(1)} MB) to ${OUT}`);
