import { describe, expect, it } from "vitest";
import { HIT } from "../feel/hits";
import motion from "../game/__fixtures__/motion.json";
import type { ClassId } from "../protocol/ClassId";
import type { Event } from "../protocol/Event";
import type { SkillInfo } from "../protocol/SkillInfo";
import { MONSTER_MOVES, type MoveSpec, type Step, classMove, landing, moveEvents } from "./moves";

const KITS = motion.kits as unknown as Record<ClassId, SkillInfo[]>;
const GAP = 4;
const ids = () => {
  let n = 100;
  return { next: () => ++n };
};
const of = <T extends Event["type"]>(steps: Step[], type: T) =>
  steps.filter((s) => s.event.type === type) as { at: number; event: Extract<Event, { type: T }> }[];

describe("gallery moves", () => {
  it("starts every class and monster move with its Action", () => {
    const moves: MoveSpec[] = [];
    for (const cls of Object.keys(KITS) as ClassId[]) KITS[cls].forEach((info, slot) => moves.push(classMove(cls, slot, info)));
    for (const m of Object.values(MONSTER_MOVES)) moves.push(m.attack, ...(m.special ? [m.special] : []));
    for (const move of moves) {
      const steps = moveEvents(move, 1, 2, GAP, ids());
      expect(steps[0]!.event, move.name).toMatchObject({ type: "Action", id: 1, skill: move.skill, windup: move.windup, area: move.area });
    }
  });

  it("sets off a frost nova as a burst named for it", () => {
    const nova = classMove("Mage", 2, KITS.Mage[2]!);
    const [burst] = of(moveEvents(nova, 1, 2, GAP, ids()), "Burst");
    expect(burst!.at).toBe(nova.windup);
    expect(burst!.event).toMatchObject({ source: { type: "Class", class: "Mage", slot: 2 }, radius: 5 });
  });

  it("flies a fireball to the target and bursts it there, heavy", () => {
    const fireball = classMove("Mage", 1, KITS.Mage[1]!);
    const steps = moveEvents(fireball, 1, 2, GAP, ids());
    const [ended] = of(steps, "ShotEnded");
    const [hit] = of(steps, "Damage");
    expect(of(steps, "Shot")[0]!.at).toBe(fireball.windup);
    expect(ended!.event.burst).toBe(3);
    expect(ended!.at).toBeCloseTo(fireball.windup + (GAP - 0.8) / 18);
    expect(hit!.at).toBe(ended!.at);
    expect(hit!.event.flags & HIT.heavy).toBe(HIT.heavy);
  });

  it("lands a leap chop short of the target and bursts where it lands", () => {
    const leap = classMove("Barbarian", 1, KITS.Barbarian[1]!);
    const [burst] = of(moveEvents(leap, 1, 2, GAP, ids()), "Burst");
    expect(burst!.event.z).toBeCloseTo(GAP - 1.2);
    expect(burst!.at).toBeCloseTo(leap.windup + leap.dash!.duration);
  });

  it("rolls a dodge its full length in any direction but toward the target", () => {
    const dodge = classMove("Rogue", 4, KITS.Rogue[4]!);
    expect(landing(dodge, GAP, { x: 1, z: 0 })).toEqual({ x: 5, z: 0 });
    expect(of(moveEvents(dodge, 1, 2, GAP, ids(), { x: 1, z: 0 }), "Damage")).toEqual([]);
  });
});
