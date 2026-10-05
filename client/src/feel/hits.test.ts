import { describe, expect, it } from "vitest";
import type { SkillRef } from "../protocol/SkillRef";
import { HEAVY, LIGHT, SLAM } from "./cues";
import {
  type BurstEvent,
  type DamageEvent,
  FLASH_GREY,
  FLASH_WHITE,
  HIT,
  SLAM_RADIUS,
  burstShake,
  healNumber,
  hitFeedback,
  strongestShake,
} from "./hits";
import { defaultSettings } from "./settings";

const ME = 1;
const mine = defaultSettings(false);
const everything = { ...mine, allNumbers: true };
const calm = { ...mine, shake: false };
const WHIRLWIND: SkillRef = { type: "Class", class: "Knight", slot: 2 };
const GOLEM_SLAM: SkillRef = { type: "Monster", kind: "SkeletonGolem", special: true };

function damage(over: Partial<DamageEvent>): DamageEvent {
  return {
    type: "Damage",
    target: 2,
    attacker: ME,
    source: { type: "Class", class: "Knight", slot: 0 },
    flags: 0,
    amount: 14,
    x: 0,
    z: 0,
    ...over,
  };
}

describe("hitFeedback", () => {
  it("styles my hits as dealt, heavy ones bigger", () => {
    expect(hitFeedback(damage({}), ME, mine).number).toEqual({ text: "14", style: "dealt" });
    expect(hitFeedback(damage({ flags: HIT.heavy, source: WHIRLWIND }), ME, mine).number).toEqual({ text: "14", style: "dealt-heavy" });
  });

  it("styles hits on me as taken and blocked hits as blocked", () => {
    expect(hitFeedback(damage({ target: ME, attacker: 7 }), ME, mine).number?.style).toBe("taken");
    expect(hitFeedback(damage({ target: ME, attacker: 7, flags: HIT.blocked }), ME, mine).number?.style).toBe("blocked");
    expect(hitFeedback(damage({ flags: HIT.blocked }), ME, mine).number?.style).toBe("blocked");
  });

  it("shows others' hits only when asked to", () => {
    const theirs = damage({ attacker: 5, target: 6 });
    expect(hitFeedback(theirs, ME, mine).number).toBeNull();
    expect(hitFeedback(theirs, ME, everything).number).toEqual({ text: "14", style: "other" });
  });

  it("names a shot a block stopped instead of showing a zero", () => {
    const absorbed = damage({ target: ME, attacker: 7, amount: 0, flags: HIT.blocked, source: { type: "Class", class: "Ranger", slot: 0 } });
    expect(hitFeedback(absorbed, ME, mine).number).toEqual({ text: "Blocked", style: "blocked" });
    expect(hitFeedback(absorbed, ME, mine).flash).toBe(FLASH_GREY);
  });

  it("flashes white, or grey when blocked", () => {
    expect(hitFeedback(damage({}), ME, mine).flash).toBe(FLASH_WHITE);
    expect(hitFeedback(damage({ flags: HIT.blocked }), ME, mine).flash).toBe(FLASH_GREY);
  });

  it("reacts by flinching, bracing when blocked and reeling when staggered", () => {
    expect(hitFeedback(damage({}), ME, mine).react).toBe("flinch");
    expect(hitFeedback(damage({ flags: HIT.blocked }), ME, mine).react).toBe("block");
    expect(hitFeedback(damage({ flags: HIT.stagger | HIT.heavy }), ME, mine).react).toBe("stagger");
  });

  it("holds both fighters for the cue's time only when I am involved", () => {
    expect(hitFeedback(damage({}), ME, mine).freeze).toEqual({ ids: [2, ME], seconds: LIGHT.hitStop });
    const spin = damage({ target: ME, attacker: 9, flags: HIT.heavy, source: { type: "Class", class: "Barbarian", slot: 2 } });
    expect(hitFeedback(spin, ME, mine).freeze).toEqual({ ids: [ME, 9], seconds: HEAVY.hitStop });
    expect(hitFeedback(damage({ attacker: 5, target: 6 }), ME, mine).freeze).toBeNull();
  });

  it("holds only the target when the attacker is unknown", () => {
    expect(hitFeedback(damage({ target: ME, attacker: null, source: null }), ME, mine).freeze).toEqual({ ids: [ME], seconds: LIGHT.hitStop });
  });

  it("shakes only for heavy hits involving me, and never when turned off", () => {
    expect(hitFeedback(damage({}), ME, mine).shake).toBe(0);
    expect(hitFeedback(damage({ flags: HIT.heavy, source: WHIRLWIND }), ME, mine).shake).toBe(HEAVY.shake);
    const slamOnMe = damage({ flags: HIT.heavy, source: GOLEM_SLAM, target: ME, attacker: 40 });
    expect(hitFeedback(slamOnMe, ME, mine).shake).toBe(SLAM.shake);
    expect(hitFeedback(slamOnMe, ME, calm).shake).toBe(0);
    expect(hitFeedback(damage({ attacker: 5, target: 6, flags: HIT.heavy, source: WHIRLWIND }), ME, mine).shake).toBe(0);
  });

  it("leaves bystanders to the slam's burst: its hit on someone else does not shake me", () => {
    expect(hitFeedback(damage({ attacker: 40, target: 6, flags: HIT.heavy, source: GOLEM_SLAM }), ME, mine).shake).toBe(0);
  });
});

describe("burstShake", () => {
  const slam: BurstEvent = { type: "Burst", owner: 40, source: GOLEM_SLAM, x: 0, z: 0, radius: 5 };

  it("shakes everyone near a boss's slam, hit or not, fading to nothing at the edge", () => {
    expect(burstShake(slam, mine, 0)).toBeCloseTo(SLAM.shake);
    expect(burstShake(slam, mine, SLAM_RADIUS / 2)).toBeCloseTo(SLAM.shake / 2);
    expect(burstShake(slam, mine, SLAM_RADIUS + 1)).toBe(0);
  });

  it("does not shake for other bursts, or when turned off", () => {
    expect(burstShake({ ...slam, source: WHIRLWIND }, mine, 0)).toBe(0);
    expect(burstShake(slam, calm, 0)).toBe(0);
  });
});

describe("healNumber", () => {
  const heal = { type: "Healed", target: ME, amount: 9, x: 0, z: 0 } as const;
  it("shows my healing in green, and others' only when asked", () => {
    expect(healNumber(heal, ME, mine)).toEqual({ text: "+9", style: "heal" });
    expect(healNumber({ ...heal, target: 3 }, ME, mine)).toBeNull();
    expect(healNumber({ ...heal, target: 3 }, ME, everything)).toEqual({ text: "+9", style: "heal" });
  });
});

describe("strongestShake", () => {
  it("takes the largest, so a hit on three monsters shakes no harder than one", () => {
    expect(strongestShake([0.35, 0.35, 0.35])).toBe(0.35);
    expect(strongestShake([0, 0.2, 0.35, 0.1])).toBe(0.35);
  });
  it("is nothing for no hits", () => {
    expect(strongestShake([])).toBe(0);
  });
});
