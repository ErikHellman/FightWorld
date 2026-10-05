// Tries each balance knob a little up and down and ranks the results by the balance score.
//
//   node tools/balance/sweep.mjs tools/balance/knobs.json [--only "Knight max_hp,Slash damage"]
//        [--factors 0.75,0.88,1.12,1.25] [--check]
//
// A knob names one number in a source file. `after` is text to find first (optional); `find` is
// the text around the number, in which `#` stands for the number itself, `~` for any other number,
// a space for any run of whitespace and `…` for anything at all. `min` and `max` bound the values
// tried. Each candidate is written into the file, scored with
// `cargo run --release -p fightworld-game --example balance -- --score`, and the file put back.
// `--check` only prints where every knob's number is.

import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** The regular expression a knob's `find` stands for; group 1 is the number. */
export function pattern(find) {
  let source = "";
  for (const ch of find) {
    if (ch === "#") source += "([0-9]+(?:\\.[0-9]+)?)";
    else if (ch === "~") source += "[0-9]+(?:\\.[0-9]+)?";
    else if (ch === " ") source += "\\s*";
    else if (ch === "…") source += "[\\s\\S]*?";
    else source += ch.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  }
  return new RegExp(source, "d");
}

/** Where a knob's number sits in `text`: its offset, its length and its value. */
export function locate(text, knob) {
  const start = knob.after === undefined ? 0 : text.indexOf(knob.after);
  if (start < 0) throw new Error(`${knob.name}: "${knob.after}" is not in the file`);
  const match = pattern(knob.find).exec(text.slice(start));
  if (!match) throw new Error(`${knob.name}: "${knob.find}" is not after "${knob.after ?? "the start"}"`);
  const [from, to] = match.indices[1];
  return { offset: start + from, length: to - from, value: Number(match[1]) };
}

/** `text` with the number at `at` replaced by `value`. */
export function withValue(text, at, value) {
  return text.slice(0, at.offset) + value + text.slice(at.offset + at.length);
}

/** `value` times `factor`, to two decimal places, written as a Rust float literal. */
export function scaled(value, factor) {
  const next = Math.round(value * factor * 100) / 100;
  return Number.isInteger(next) ? next.toFixed(1) : String(next);
}

/** Whether a knob may take `value`. */
export function allowed(knob, value) {
  return (knob.min === undefined || value >= knob.min) && (knob.max === undefined || value <= knob.max);
}

/** The 1-based line of `offset` in `text`. */
export function lineOf(text, offset) {
  return text.slice(0, offset).split("\n").length;
}

function score() {
  const out = execFileSync(
    "cargo",
    ["run", "--release", "-q", "-p", "fightworld-game", "--example", "balance", "--", "--score"],
    { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] },
  );
  const total = /^total (-?[0-9.]+)$/m.exec(out);
  if (!total) throw new Error(`the score printed no total:\n${out}`);
  return Number(total[1]);
}

function option(args, name) {
  const i = args.indexOf(name);
  return i < 0 ? undefined : args[i + 1];
}

function main() {
  // Ctrl-C waits for the candidate being scored, so its file is put back before the tool stops.
  process.on("SIGINT", () => process.exit(130));
  const args = process.argv.slice(2);
  const knobs = JSON.parse(readFileSync(args[0], "utf8"));
  const only = option(args, "--only")?.split(",").map((name) => name.trim());
  const unknown = (only ?? []).filter((name) => !knobs.some((k) => k.name === name));
  if (unknown.length > 0) throw new Error(`no such knobs: ${unknown.join(", ")}`);
  const chosen = only ? knobs.filter((k) => only.includes(k.name)) : knobs;
  const factors = (option(args, "--factors") ?? "0.75,0.88,1.12,1.25").split(",").map(Number);
  if (args.includes("--check")) {
    for (const knob of chosen) {
      const text = readFileSync(knob.file, "utf8");
      const at = locate(text, knob);
      console.log(`${knob.name}: ${at.value} (${knob.file}:${lineOf(text, at.offset)})`);
    }
    return;
  }
  const base = score();
  console.log(`baseline ${base.toFixed(1)}`);
  const results = [];
  for (const knob of chosen) {
    const original = readFileSync(knob.file, "utf8");
    const at = locate(original, knob);
    for (const factor of factors) {
      const value = scaled(at.value, factor);
      if (Number(value) === at.value || !allowed(knob, Number(value))) continue;
      writeFileSync(knob.file, withValue(original, at, value));
      try {
        const total = score();
        results.push({ name: knob.name, from: at.value, to: value, total, where: `${knob.file}:${lineOf(original, at.offset)}` });
        console.log(`${knob.name} ${at.value} -> ${value}: ${total.toFixed(1)}`);
      } finally {
        writeFileSync(knob.file, original);
      }
    }
  }
  results.sort((a, b) => a.total - b.total);
  console.log(`\nbest first, against the baseline ${base.toFixed(1)}:`);
  for (const r of results.slice(0, 20)) {
    console.log(`${(r.total - base).toFixed(1).padStart(7)}  ${r.name}: ${r.from} -> ${r.to}  (${r.where})`);
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
