import { describe, expect, it } from "vitest";
import type { MonsterKind } from "../protocol/MonsterKind";
import { type Body, type Seen, Situation, crowdLevel } from "./situation";

const ME = { id: 1, x: 0, z: 0, dead: false };
const monster = (id: number, x: number, kind: MonsterKind = "SkeletonMinion", dead = false): Body => ({ id, monster: kind, x, z: 0, dead, inTavern: false });
const player = (id: number, inTavern = true, dead = false): Body => ({ id, monster: null, x: 0, z: 1000, dead, inTavern });
const seen = (now: number, bodies: Body[], over: Partial<Seen> = {}): Seen => ({ now, me: ME, bodies, tavern: false, ...over });

describe("Situation", () => {
  it("is calm with nothing near, in danger with a living monster within 6 m", () => {
    const s = new Situation();
    expect(s.update(seen(0, [monster(2, 10)])).intensity).toBe(1);
    expect(s.update(seen(0.1, [monster(2, 6)])).intensity).toBe(2);
    expect(s.update(seen(0.2, [monster(2, 5, "SkeletonMinion", true)])).intensity).toBe(1);
  });

  it("is in danger when a monster within 15 m is coming closer, not when it holds still", () => {
    const s = new Situation();
    for (let t = 0; t <= 1; t += 0.1) s.update(seen(t, [monster(2, 14 - 2 * t)]));
    expect(s.update(seen(1.05, [monster(2, 12)])).intensity).toBe(2);
    for (let t = 1.1; t <= 2.5; t += 0.1) s.update(seen(t, [monster(2, 12)]));
    expect(s.update(seen(2.6, [monster(2, 12)])).intensity).toBe(1);
  });

  it("fights for 8 s after a hit on or by the player, or one within 25 m", () => {
    const s = new Situation();
    s.hit({ attacker: 9, target: 8, x: 30, z: 0 }, ME, 0);
    expect(s.update(seen(0, [])).intensity).toBe(1);
    s.hit({ attacker: 9, target: 8, x: 20, z: 0 }, ME, 1);
    expect(s.update(seen(1, [])).intensity).toBe(3);
    expect(s.update(seen(8.9, [])).intensity).toBe(3);
    expect(s.update(seen(9, [])).intensity).toBe(1);
    s.hit({ attacker: 1, target: 9, x: 100, z: 0 }, ME, 10);
    expect(s.update(seen(10, [])).intensity).toBe(3);
    s.hit({ attacker: 9, target: 1, x: 100, z: 0 }, ME, 20);
    expect(s.update(seen(20, [])).intensity).toBe(3);
  });

  it("follows a boss from 40 m until past 55 m, and lets go of one that vanishes", () => {
    const s = new Situation();
    expect(s.update(seen(0, [monster(5, 41, "BlackKnight")])).boss).toBe(false);
    expect(s.update(seen(1, [monster(5, 40, "BlackKnight")])).boss).toBe(true);
    expect(s.update(seen(2, [monster(5, 55, "BlackKnight")])).boss).toBe(true);
    expect(s.update(seen(3, [monster(5, 55.1, "BlackKnight")])).boss).toBe(false);
    expect(s.update(seen(4, [monster(6, 30, "SkeletonGolem")])).boss).toBe(true);
    expect(s.update(seen(5, [monster(7, 10, "OrcBrute")])).boss).toBe(false);
  });

  it("cheers once when the boss falls", () => {
    const s = new Situation();
    s.update(seen(0, [monster(5, 20, "BlackKnight")]));
    expect(s.update(seen(1, [monster(5, 20, "BlackKnight", true)]))).toMatchObject({ boss: false, victory: true });
    expect(s.update(seen(2, [monster(5, 20, "BlackKnight", true)])).victory).toBe(false);
  });

  it("plays to the tavern's crowd there, not to fights", () => {
    expect([1, 2, 4, 5, 9].map(crowdLevel)).toEqual([1, 2, 2, 3, 3]);
    const s = new Situation();
    const crowd = (n: number) => Array.from({ length: n }, (_, i) => player(i + 1));
    s.hit({ attacker: 1, target: 9, x: 0, z: 0 }, ME, 0);
    expect(s.update(seen(0, crowd(1), { tavern: true })).intensity).toBe(1);
    expect(s.update(seen(0, crowd(3), { tavern: true })).intensity).toBe(2);
    expect(s.update(seen(0, crowd(5), { tavern: true })).intensity).toBe(3);
    expect(s.update(seen(0, [...crowd(4), player(9, false), player(10, true, true)], { tavern: true })).intensity).toBe(2);
  });

  it("rises calm: the fight that killed the player, or goes on over the body, is over", () => {
    const s = new Situation();
    s.hit({ attacker: 9, target: 1, x: 0, z: 0 }, ME, 0);
    expect(s.update(seen(0, [], { me: { ...ME, dead: true } })).dead).toBe(true);
    s.hit({ attacker: 9, target: 8, x: 3, z: 0 }, ME, 2);
    s.update(seen(2.5, [], { me: { ...ME, dead: true } }));
    expect(s.update(seen(5, [])).intensity).toBe(1);
  });

  it("says whether the player is dead", () => {
    const s = new Situation();
    expect(s.update(seen(0, [], { me: { ...ME, dead: true } })).dead).toBe(true);
    expect(s.update(seen(5, [])).dead).toBe(false);
  });
});
