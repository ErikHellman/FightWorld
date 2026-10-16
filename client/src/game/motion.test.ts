import { describe, expect, it } from "vitest";
// Written by crates/game/tests/motion_fixture.rs (motion_fixture_is_current).
import fixture from "./__fixtures__/motion.json";
import type { SkillInfo } from "../protocol/SkillInfo";
import { CRYPT } from "../world/cryptFixture";
import { TAVERN } from "../world/tavernFixture";
import { type MoveDef, type MoveEnv, Predictor, moveDef } from "./prediction";

const SLOTS: Record<string, number> = { Attack: 0, Skill1: 1, Skill2: 2, Skill3: 3, Dodge: 4 };
const KITS = fixture.kits as unknown as Record<string, SkillInfo[]>;

const fixtureEnv: MoveEnv = {
  radius: fixture.radius,
  playerRadius: fixture.player_radius,
  colliders: fixture.colliders.map(([x, z, r]) => ({ x: x!, z: z!, r: r! })),
  creeks: [],
  wadeHalfWidth: 3.5,
  wadeSpeedFactor: 0.55,
  tavern: TAVERN,
  crypt: CRYPT,
  bridges: [],
};

function field(radius: number): MoveEnv {
  return { radius, playerRadius: 0.5, colliders: [], creeks: [], wadeHalfWidth: 3.5, wadeSpeedFactor: 0.55, tavern: TAVERN, crypt: CRYPT, bridges: [] };
}

const DODGE: MoveDef = { windup: 0, lock: 0.25, lockMove: 0, motion: { type: "Dash", distance: 5, duration: 0.25 } };
const SWING: MoveDef = { windup: 0.25, lock: 0.45, lockMove: 0.4, motion: null };

describe("the shared motion fixture", () => {
  for (const scenario of fixture.scenarios) {
    it(`moves as the server does: ${scenario.name}`, () => {
      const kit = KITS[scenario.class]!;
      const p = new Predictor(fixtureEnv, fixture.speed, fixture.dt, { x: scenario.x, z: scenario.z }, scenario.facing);
      scenario.steps.forEach((step, i) => {
        const slot = SLOTS[step.action];
        const press = slot === undefined ? null : { slot, def: moveDef(kit[slot]!) };
        const { started } = p.applyLocal(step.move[0]!, step.move[1]!, step.aim[0]!, step.aim[1]!, press);
        expect(started.map((s) => s.slot), `${scenario.name}, step ${i}: started`).toEqual(step.started);
        expect(Math.abs(p.pos.x - step.x), `${scenario.name}, step ${i}: x ${p.pos.x} vs ${step.x}`).toBeLessThan(0.01);
        expect(Math.abs(p.pos.z - step.z), `${scenario.name}, step ${i}: z ${p.pos.z} vs ${step.z}`).toBeLessThan(0.01);
      });
    });
  }

  it("covers rolls, a leap, a dash, a charge, blinks, a lock, a rock, the edge and a buffered press", () => {
    expect(fixture.scenarios.length).toBeGreaterThanOrEqual(11);
    expect(fixture.scenarios.map((s) => s.name)).toContain("dodge pressed during a swing");
    expect(fixture.scenarios.map((s) => s.name)).toContain("shield bash charge");
  });
});

describe("predicting the player's own moves", () => {
  it("rolls where the player faces when not walking", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    const { started } = p.applyLocal(0, 0, 0, 1, { slot: 4, def: DODGE });
    expect(started.map((s) => s.seq)).toEqual([1]);
    for (let i = 0; i < 6; i++) p.applyLocal(0, 0, 0, 1);
    expect(p.pos.z).toBeCloseTo(5);
    expect(p.pos.x).toBeCloseTo(0);
  });

  it("carries an acknowledged roll on from where the server puts the player", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(0, 0, 0, 1, { slot: 4, def: DODGE });
    p.applyLocal(0, 0, 0, 1);
    p.applyLocal(0, 0, 0, 1);
    expect(p.pos.z).toBeCloseTo(2);
    p.reconcile({ x: 0.3, z: 1 }, 2);
    expect(p.pos.x).toBeCloseTo(0.3);
    expect(p.pos.z).toBeCloseTo(2);
  });

  it("undoes a refused roll", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(0, 0, 0, 1, { slot: 4, def: DODGE });
    p.applyLocal(0, 0, 0, 1);
    p.applyLocal(0, 0, 0, 1);
    p.cancel(1);
    p.reconcile({ x: 0, z: 0 }, 1);
    expect(p.pos).toEqual({ x: 0, z: 0 });
    expect(p.state.dash).toBeNull();
    expect(p.state.lock).toBe(0);
  });

  it("stops a roll when the player is stunned", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(0, 0, 0, 1, { slot: 4, def: DODGE });
    p.applyLocal(0, 0, 0, 1);
    p.interrupt();
    p.reconcile({ x: 0, z: 1 }, 2);
    p.applyLocal(0, 0, 0, 1);
    p.applyLocal(0, 0, 0, 1);
    expect(p.pos.z).toBeCloseTo(1);
  });

  it("a door ends a roll, as the server's door interrupts", () => {
    // Rolling south into the tavern entrance: through the door, then no more roll inside.
    const p = new Predictor(field(250), 7, 0.05, { x: TAVERN.entrance.x, z: -18.5 }, Math.PI);
    p.applyLocal(0, -1, 0, -1, { slot: 4, def: DODGE });
    for (let i = 0; i < 6; i++) p.applyLocal(0, 0, 0, -1);
    expect(p.pos).toEqual({ x: TAVERN.entrance.to_x, z: TAVERN.entrance.to_z });
    expect(p.state.dash).toBeNull();
  });

  it("a press while busy waits, then starts when the swing's lock ends", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    const starts: number[] = [];
    for (let i = 0; i < 12; i++) {
      const press = i === 0 ? { slot: 0, def: SWING } : i === 5 ? { slot: 4, def: DODGE } : null;
      for (const s of p.applyLocal(0, 0, 0, 1, press).started) starts.push(i, s.seq);
    }
    // The swing on step 0 (seq 1); the dodge pressed on step 5 (seq 6) starts on step 9.
    expect(starts).toEqual([0, 1, 9, 6]);
  });

  it("a held attack is not remembered while busy", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    const starts: number[] = [];
    for (let i = 0; i < 12; i++) {
      if (p.applyLocal(0, 0, 0, 1, { slot: 0, def: SWING }).started.length > 0) starts.push(i);
    }
    expect(starts).toEqual([0, 9]);
  });

  it("walks at the swing's lock speed while it locks", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(1, 0, 1, 0, { slot: 0, def: SWING });
    const x = p.pos.x;
    p.applyLocal(1, 0, 1, 0);
    expect(p.pos.x - x).toBeCloseTo(7 * 0.05 * 0.4);
  });
});
