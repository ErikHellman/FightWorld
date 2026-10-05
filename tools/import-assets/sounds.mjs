// Makes client/public/assets/sounds from the curated list in sound-list.mjs: one loudness-matched
// .mp3 per variant, sounds.json (sound ids to files) and CREDITS.md.
// Usage: node tools/import-assets/sounds.mjs   (needs ffmpeg; SOUND_PACKS_DIR overrides the pack folder,
// SOUNDS_OUT the output, for trying a change without touching the committed sounds)
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { PACKS, SOUNDS } from "./sound-list.mjs";

const PACKS_DIR = process.env.SOUND_PACKS_DIR ?? join(homedir(), "Documents/FightWorld Sound Packs");
const OUT = process.env.SOUNDS_OUT ?? resolve(dirname(fileURLToPath(import.meta.url)), "../../client/public/assets/sounds");
/** A one-shot's loudest 10 ms lands here (dBFS), before its own gain; a short window, so a click counts as loud as it sounds. */
const SHOT_LEVEL = -12;
/** A loop's integrated loudness (LUFS), before its own gain. */
const LOOP_LEVEL = -20;
/** Nothing peaks above this (dBFS). */
const CEILING = -1;
/** Seconds of fade at the start and end of a take cut from a longer recording, so the cut does not click. */
const CUT_FADE_IN = 0.005;
const CUT_FADE_OUT = 0.03;

const source = (pack, file) => join(PACKS_DIR, PACKS[pack].dir, file);
const cut = (start, end) => (start === undefined ? [] : ["-ss", String(start), "-to", String(end)]);

/** Runs ffmpeg and returns its log, where its filters report what they measured. */
function ffmpeg(args) {
  const run = spawnSync("ffmpeg", ["-hide_banner", "-nostats", ...args], { encoding: "utf8", maxBuffer: 1 << 26 });
  if (run.error) throw run.error;
  if (run.status !== 0) throw new Error(`ffmpeg ${args.join(" ")}\n${run.stderr}`);
  return run.stderr;
}

/** The filter that folds a recording to one channel, the same way when measuring and when writing. */
function mono(path) {
  const probe = spawnSync("ffprobe", ["-v", "error", "-select_streams", "a:0", "-show_entries", "stream=channels", "-of", "csv=p=0", path], {
    encoding: "utf8",
  });
  if (probe.error) throw probe.error;
  return Number(probe.stdout.trim()) === 1 ? "anull" : "pan=mono|c0=0.5*c0+0.5*c1";
}

/** The last number `pattern` finds in `log`. */
function last(log, pattern) {
  const found = [...log.matchAll(pattern)];
  if (found.length === 0) throw new Error(`no ${pattern} in:\n${log}`);
  return Number(found.at(-1)[1]);
}

/** How loud a recording is: integrated loudness for a loop, the loudest 10 ms for a one-shot; and its peak. */
function measure(path, start, end, loop) {
  if (loop) {
    const log = ffmpeg(["-i", path, "-af", "ebur128=peak=true", "-f", "null", "-"]);
    return { level: last(log, /I:\s+(-?[\d.]+) LUFS/g), peak: last(log, /Peak:\s+(-?[\d.]+) dBFS/g) };
  }
  // Measured as it will be written: in mono.
  const stats = `${mono(path)},astats=length=0.01:measure_perchannel=none:measure_overall=Peak_level+RMS_peak`;
  const log = ffmpeg([...cut(start, end), "-i", path, "-af", stats, "-f", "null", "-"]);
  return { level: last(log, /RMS peak dB: (-?[\d.]+)/g), peak: last(log, /Peak level dB: (-?[\d.]+)/g) };
}

/** Writes one variant: cut, faded at the cut, turned by `gain` dB; mono for one-shots, stereo for loops. */
function encode(path, start, end, loop, gain, out) {
  const filters = loop ? [] : [mono(path)];
  if (start !== undefined) {
    filters.push(`afade=t=in:d=${CUT_FADE_IN}`, `afade=t=out:st=${(end - start - CUT_FADE_OUT).toFixed(3)}:d=${CUT_FADE_OUT}`);
  }
  filters.push(`volume=${gain.toFixed(2)}dB`);
  const format = loop ? ["-ac", "2", "-b:a", "128k"] : ["-b:a", "96k"];
  ffmpeg(["-y", ...cut(start, end), "-i", path, "-af", filters.join(","), "-ar", "44100", ...format, "-c:a", "libmp3lame", out]);
}

const missing = [];
for (const [id, sound] of Object.entries(SOUNDS)) {
  if (sound.variants.length < 1 || sound.variants.length > 4) missing.push(`${id}: ${sound.variants.length} variants, not 1 to 4`);
  for (const [pack, file] of sound.variants) {
    if (!PACKS[pack]) missing.push(`${id}: no pack "${pack}"`);
    else if (!existsSync(source(pack, file))) missing.push(source(pack, file));
  }
}
if (missing.length > 0) {
  console.error(`Missing from ${PACKS_DIR}:\n${missing.map((m) => `  ${m}`).join("\n")}`);
  process.exit(1);
}

// Everything in OUT is made here, so start clean: no sound left over from an older list.
rmSync(OUT, { recursive: true, force: true });
mkdirSync(OUT, { recursive: true });
const manifest = { license: "CC0, see CREDITS.md", sounds: {} };
const made = [];
let bytes = 0;
for (const [id, sound] of Object.entries(SOUNDS)) {
  const loop = sound.loop ?? false;
  manifest.sounds[id] = sound.variants.map(([pack, file, start, end], i) => {
    const name = `${id}.${i + 1}.mp3`;
    const path = source(pack, file);
    const { level, peak } = measure(path, start, end, loop);
    const gain = Math.min((loop ? LOOP_LEVEL : SHOT_LEVEL) - level, CEILING - peak) + (sound.gain ?? 0);
    encode(path, start, end, loop, gain, join(OUT, name));
    bytes += statSync(join(OUT, name)).size;
    made.push({ name, pack, file, start, end });
    return `sounds/${name}`;
  });
}

const take = (start, end) => (start === undefined ? "whole" : `${start}–${end} s`);
const credits = [
  "# Sound credits",
  "",
  "Every sound here is cut from a recording in one of these packs, converted to MP3 and loudness-matched by",
  "`tools/import-assets/sounds.mjs`. All of them are dedicated to the public domain under",
  "[CC0](https://creativecommons.org/publicdomain/zero/1.0/); credit is not required, but it is due.",
  "",
  "| Pack | Author | Licence |",
  "|---|---|---|",
  ...Object.values(PACKS).map((p) => `| [${p.name}](${p.url}) | ${p.author} | CC0 |`),
  "",
  "| File | Pack | Author | Licence | Recording | Take |",
  "|---|---|---|---|---|---|",
  ...made.map((m) => `| ${m.name} | ${PACKS[m.pack].name} | ${PACKS[m.pack].author} | CC0 | ${m.file} | ${take(m.start, m.end)} |`),
  "",
];
writeFileSync(join(OUT, "sounds.json"), `${JSON.stringify(manifest, null, 2)}\n`);
writeFileSync(join(OUT, "CREDITS.md"), credits.join("\n"));
console.log(`Wrote ${made.length} files for ${Object.keys(SOUNDS).length} sounds (${(bytes / 1e6).toFixed(1)} MB) to ${OUT}`);
