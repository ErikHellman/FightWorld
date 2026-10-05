import { describe, expect, it } from "vitest";
import type { SelfState } from "../protocol/SelfState";
import type { SkillInfo } from "../protocol/SkillInfo";
import { FLAG } from "../ui/status";
import { ActionPredictor, REFUSAL_WAIT_SECONDS, type SelfView, blowAt, slotOf } from "./actions";
import { type Press, moveDef } from "./prediction";

function skill(over: Partial<SkillInfo> = {}): SkillInfo {
  return {
    name: "Swing",
    cost: 0,
    cooldown: 1,
    unlock_level: 1,
    windup: 0.25,
    lock: 0.45,
    lock_move: 0.4,
    anim: "Slash",
    heavy: false,
    area: null,
    motion: null,
    volley: null,
    ...over,
  };
}

const KIT: SkillInfo[] = [
  skill(),
  skill({ name: "Bash", cost: 25, cooldown: 7 }),
  skill({ name: "Spin", cost: 35, cooldown: 9, unlock_level: 3 }),
  skill({ name: "Blink", cost: 20, cooldown: 8, unlock_level: 6, windup: 0, motion: { type: "Teleport", distance: 9 } }),
  skill({ name: "Dodge", cost: 20, cooldown: 1.2, windup: 0, lock: 0.25, lock_move: 0, motion: { type: "Dash", distance: 5, duration: 0.25 } }),
];

function you(over: Partial<SelfState> = {}): SelfState {
  return { resource: 100, cooldowns: [0, 0, 0, 0, 0], speed_factor: 1, level: 6, xp: 0, xp_next: 100, potion_cooldown: 0, action_seq: 0, ...over };
}

function view(over: Partial<SelfView> = {}): SelfView {
  return { you: you(), flags: 0, age: 0, inRoom: false, ...over };
}

function press(seq: number, slot: number): Press {
  return { seq, slot, moveX: 0, moveZ: 0, def: moveDef(KIT[slot]!) };
}

describe("deciding whether a press can start", () => {
  it("allows a ready move", () => {
    expect(new ActionPredictor(KIT).allows(1, view(), 0)).toBe(true);
  });

  it("refuses what the server would refuse", () => {
    const a = new ActionPredictor(KIT);
    expect(a.allows(3, view({ you: you({ level: 5 }) }), 0), "not unlocked").toBe(false);
    expect(a.allows(1, view({ you: you({ cooldowns: [0, 2, 0, 0, 0] }) }), 0), "cooling down").toBe(false);
    expect(a.allows(1, view({ you: you({ resource: 24 }) }), 0), "unaffordable").toBe(false);
    for (const flag of [FLAG.dead, FLAG.stunned, FLAG.staggered]) expect(a.allows(0, view({ flags: flag }), 0)).toBe(false);
    expect(a.allows(4, view({ flags: FLAG.rooted }), 0), "rooted dodge").toBe(false);
    expect(a.allows(0, view({ flags: FLAG.rooted }), 0), "rooted swing").toBe(true);
    expect(a.allows(0, view({ inRoom: true }), 0), "in the tavern").toBe(false);
    expect(a.allows(9, view(), 0), "no such slot").toBe(false);
  });

  it("counts time since the snapshot against a cooldown", () => {
    const a = new ActionPredictor(KIT);
    expect(a.allows(1, view({ you: you({ cooldowns: [0, 0.5, 0, 0, 0] }), age: 0.6 }), 0)).toBe(true);
  });

  it("counts its own predictions until the server reports them", () => {
    const a = new ActionPredictor(KIT);
    a.started(press(1, 1), 0);
    expect(a.allows(1, view(), 100), "on its predicted cooldown").toBe(false);
    expect(a.allows(2, view({ you: you({ resource: 50 }) }), 100), "50 less 25 is short of 35").toBe(false);
    expect(a.cooldowns(you(), 0, 1000)[1]).toBeCloseTo(6);
  });
});

describe("hearing back from the server", () => {
  it("swallows the Action of a predicted move once, and plays one it did not predict", () => {
    const a = new ActionPredictor(KIT);
    a.started(press(1, 0), 0);
    expect(a.heard(0)).toBe(true);
    expect(a.heard(0)).toBe(false);
    expect(a.heard(4)).toBe(false);
  });

  it("takes held-attack swings in order", () => {
    const a = new ActionPredictor(KIT);
    a.started(press(1, 0), 0);
    expect(a.heard(0)).toBe(true);
    a.started(press(15, 0), 700);
    expect(a.snapshot(14, 1, 750)).toEqual([]);
    expect(a.heard(0)).toBe(true);
    expect(a.snapshot(15, 15, 800)).toEqual([]);
    expect(a.heard(0)).toBe(false);
  });

  it("rolls back a press the server never started", () => {
    const a = new ActionPredictor(KIT);
    a.started(press(3, 1), 0);
    expect(a.snapshot(3, 0, 50), "it may still be in the server's buffer").toEqual([]);
    const refused = a.snapshot(3, 0, 50 + REFUSAL_WAIT_SECONDS * 1000);
    expect(refused.map((p) => p.seq)).toEqual([3]);
    expect(a.cooldowns(you(), 0, 500)[1], "the cooldown snaps back").toBe(0);
    expect(a.allows(1, view(), 500)).toBe(true);
    expect(a.snapshot(4, 0, 2000)).toEqual([]);
  });

  it("does not roll back a press the server started late from its buffer", () => {
    const a = new ActionPredictor(KIT);
    a.started(press(3, 4), 0);
    expect(a.snapshot(3, 0, 50)).toEqual([]);
    expect(a.snapshot(5, 3, 150)).toEqual([]);
    expect(a.snapshot(9, 3, 1000)).toEqual([]);
  });

  it("knows whether a refused press is the latest", () => {
    const a = new ActionPredictor(KIT);
    a.started(press(1, 1), 0);
    a.snapshot(1, 0, 50);
    a.started(press(5, 4), 100);
    a.heard(4);
    const refused = a.snapshot(5, 5, 50 + REFUSAL_WAIT_SECONDS * 1000);
    expect(refused.map((p) => p.seq)).toEqual([1]);
    expect(a.latest).toBe(5);
  });
});

describe("move timing", () => {
  it("lands a dash's blow after the dash", () => {
    expect(blowAt(KIT[0]!)).toBeCloseTo(0.25);
    expect(blowAt(KIT[4]!)).toBeCloseTo(0.25);
    expect(blowAt(skill({ windup: 0.1, motion: { type: "Dash", distance: 7, duration: 0.3 } }))).toBeCloseTo(0.4);
    expect(blowAt(KIT[3]!)).toBe(0);
  });

  it("maps actions to kit slots", () => {
    expect(["None", "Attack", "Skill1", "Skill2", "Skill3", "Dodge"].map((a) => slotOf(a as never))).toEqual([null, 0, 1, 2, 3, 4]);
  });
});
