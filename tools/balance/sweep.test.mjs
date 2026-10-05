import assert from "node:assert/strict";
import { test } from "node:test";

import { allowed, lineOf, locate, scaled, withValue } from "./sweep.mjs";

const SOURCE = `static KNIGHT: ClassKit = ClassKit {
    max_hp: 195.0,
    attack: skill("Slash", 0.0, 0.7, 0.25, 0.45, 0.4, Anim::Slash, arc(3.0, 0.96, 14.0)).hits(25.0, 0.0),
    skills: [
        skill(
            "Whirlwind",
            35.0,
            9.0,
`;

test("a knob finds its number after its anchor", () => {
  assert.equal(locate(SOURCE, { name: "hp", after: "static KNIGHT", find: "max_hp: #" }).value, 195);
  assert.equal(locate(SOURCE, { name: "damage", after: 'skill("Slash"', find: "arc(~, ~, #)" }).value, 14);
  assert.equal(locate(SOURCE, { name: "cooldown", after: '"Whirlwind"', find: '"Whirlwind", ~, #' }).value, 9);
});

test("the number found is the marked one, even when an equal one comes first", () => {
  const text = "arc(14.0, 0.5, 14.0)";
  const at = locate(text, { name: "x", find: "arc(~, ~, #)" });
  assert.equal(at.offset, 15);
  assert.equal(text.slice(at.offset, at.offset + at.length), "14.0");
});

test("a knob that matches nothing names itself", () => {
  assert.throws(() => locate(SOURCE, { name: "Ghost", after: "static GHOST", find: "max_hp: #" }), /Ghost/);
  assert.throws(() => locate(SOURCE, { name: "Ghost", find: "speed: #" }), /Ghost/);
});

test("scaling rounds to two places and keeps a float literal", () => {
  assert.equal(scaled(70, 1.12), "78.4");
  assert.equal(scaled(3, 1.25), "3.75");
  assert.equal(scaled(8, 1.25), "10.0");
  assert.equal(scaled(0.7, 0.88), "0.62");
});

test("a candidate rewrites only the knob's number", () => {
  const at = locate(SOURCE, { name: "hp", after: "static KNIGHT", find: "max_hp: #" });
  const next = withValue(SOURCE, at, "243.75");
  assert.match(next, /max_hp: 243\.75,/);
  assert.equal(withValue(next, { ...at, length: "243.75".length }, "195.0"), SOURCE);
  assert.equal(lineOf(SOURCE, at.offset), 2);
});

test("bounds keep a number inside the spec's range", () => {
  assert.ok(allowed({ min: 60, max: 100 }, 90));
  assert.ok(!allowed({ min: 60, max: 100 }, 112));
  assert.ok(!allowed({ min: 60, max: 100 }, 52.5));
  assert.ok(allowed({}, 1000));
});
