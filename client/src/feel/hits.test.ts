import { describe, expect, it } from "vitest";
import { HEAVY, LIGHT, SLAM } from "./cues";
import { type DamageEvent, FLASH_GREY, FLASH_WHITE, HIT, SLAM_RADIUS, healNumber, hitFeedback, strongestShake } from "./hits";
import { defaultSettings } from "./settings";

const ME = 1;
const mine = defaultSettings(false);
const everything = { ...mine, allNumbers: true };
const calm = { ...mine, shake: false };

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
    expect(hitFeedback(damage({}), ME, mine, 0).number).toEqual({ text: "14", style: "dealt" });
    const heavy = hitFeedback(damage({ flags: HIT.heavy, source: { type: "Class", class: "Knight", slot: 2 } }), ME, mine, 0);
    expect(heavy.number).toEqual({ text: "14", style: "dealt-heavy" });
  });

  it("styles hits on me as taken and blocked hits as blocked", () => {
    expect(hitFeedback(damage({ target: ME, attacker: 7 }), ME, mine, 0).number?.style).toBe("taken");
    expect(hitFeedback(damage({ target: ME, attacker: 7, flags: HIT.blocked }), ME, mine, 0).number?.style).toBe("blocked");
    expect(hitFeedback(damage({ flags: HIT.blocked }), ME, mine, 0).number?.style).toBe("blocked");
  });

  it("shows others' hits only when asked to", () => {
    const theirs = damage({ attacker: 5, target: 6 });
    expect(hitFeedback(theirs, ME, mine, 3).number).toBeNull();
    expect(hitFeedback(theirs, ME, everything, 3).number).toEqual({ text: "14", style: "other" });
  });

  it("names a shot a block stopped instead of showing a zero", () => {
    const absorbed = damage({ target: ME, attacker: 7, amount: 0, flags: HIT.blocked, source: { type: "Class", class: "Ranger", slot: 0 } });
    expect(hitFeedback(absorbed, ME, mine, 0).number).toEqual({ text: "Blocked", style: "blocked" });
    expect(hitFeedback(absorbed, ME, mine, 0).flash).toBe(FLASH_GREY);
  });

  it("flashes white, or grey when blocked", () => {
    expect(hitFeedback(damage({}), ME, mine, 0).flash).toBe(FLASH_WHITE);
    expect(hitFeedback(damage({ flags: HIT.blocked }), ME, mine, 0).flash).toBe(FLASH_GREY);
  });

  it("reacts by flinching, bracing when blocked and reeling when staggered", () => {
    expect(hitFeedback(damage({}), ME, mine, 0).react).toBe("flinch");
    expect(hitFeedback(damage({ flags: HIT.blocked }), ME, mine, 0).react).toBe("block");
    expect(hitFeedback(damage({ flags: HIT.stagger | HIT.heavy }), ME, mine, 0).react).toBe("stagger");
  });

  it("holds both fighters for the cue's time only when I am involved", () => {
    expect(hitFeedback(damage({}), ME, mine, 0).freeze).toEqual({ ids: [2, ME], seconds: LIGHT.hitStop });
    expect(hitFeedback(damage({ target: ME, attacker: 9, flags: HIT.heavy, source: { type: "Class", class: "Barbarian", slot: 2 } }), ME, mine, 0).freeze).toEqual({
      ids: [ME, 9],
      seconds: HEAVY.hitStop,
    });
    expect(hitFeedback(damage({ attacker: 5, target: 6 }), ME, mine, 2).freeze).toBeNull();
  });

  it("holds only the target when the attacker is unknown", () => {
    expect(hitFeedback(damage({ target: ME, attacker: null, source: null }), ME, mine, 0).freeze).toEqual({
      ids: [ME],
      seconds: LIGHT.hitStop,
    });
  });

  it("shakes only for heavy hits involving me, or a boss slam nearby, and never when turned off", () => {
    const slam = { type: "Monster", kind: "SkeletonGolem", special: true } as const;
    expect(hitFeedback(damage({}), ME, mine, 0).shake).toBe(0);
    expect(hitFeedback(damage({ flags: HIT.heavy, source: { type: "Class", class: "Knight", slot: 2 } }), ME, mine, 0).shake).toBe(HEAVY.shake);
    const nearby = damage({ attacker: 40, target: 6, flags: HIT.heavy, source: slam });
    expect(hitFeedback(nearby, ME, mine, 0).shake).toBeCloseTo(SLAM.shake);
    expect(hitFeedback(nearby, ME, mine, SLAM_RADIUS / 2).shake).toBeCloseTo(SLAM.shake / 2);
    expect(hitFeedback(nearby, ME, mine, SLAM_RADIUS + 1).shake).toBe(0);
    expect(hitFeedback(damage({ flags: HIT.heavy, source: slam, target: ME, attacker: 40 }), ME, calm, 0).shake).toBe(0);
    // A heavy move's hit by someone else, far from a boss, does not shake me.
    expect(hitFeedback(damage({ attacker: 5, target: 6, flags: HIT.heavy, source: { type: "Class", class: "Knight", slot: 2 } }), ME, mine, 1).shake).toBe(0);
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
