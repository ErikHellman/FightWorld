import { describe, expect, it } from "vitest";
import type { ClassId } from "../protocol/ClassId";
import type { MonsterKind } from "../protocol/MonsterKind";
// Written by crates/game/tests/motion_fixture.rs: every class's kit as the server sends it.
import motion from "../game/__fixtures__/motion.json";
import type { SkillInfo } from "../protocol/SkillInfo";
import { CLASS_CUES, HEAVY, LIGHT, MONSTER_CUES, SLAM, skillCue } from "./cues";

const KITS = motion.kits as unknown as Record<ClassId, SkillInfo[]>;
// Monsters whose basic attack is a heavy smash; every special is heavy.
const HEAVY_ATTACKS: MonsterKind[] = ["SkeletonGolem", "OrcBrute", "BlackKnight"];

describe("cues", () => {
  it("has a cue for every class slot and every monster move", () => {
    expect(Object.keys(CLASS_CUES)).toHaveLength(7);
    for (const cues of Object.values(CLASS_CUES)) expect(cues).toHaveLength(5);
    expect(Object.keys(MONSTER_CUES)).toHaveLength(11);
  });

  it("shakes for exactly the moves the server calls heavy", () => {
    for (const [cls, cues] of Object.entries(CLASS_CUES) as [ClassId, readonly unknown[]][]) {
      cues.forEach((_, slot) => {
        const cue = skillCue({ type: "Class", class: cls, slot });
        expect(cue.shake > 0, `${cls} slot ${slot}`).toBe(KITS[cls][slot]!.heavy);
      });
    }
    for (const kind of Object.keys(MONSTER_CUES) as MonsterKind[]) {
      expect(skillCue({ type: "Monster", kind, special: true }).shake).toBeGreaterThan(0);
      expect(skillCue({ type: "Monster", kind, special: false }).shake > 0, kind).toBe(HEAVY_ATTACKS.includes(kind));
    }
  });

  it("gives the bosses' slams the strongest shake", () => {
    expect(skillCue({ type: "Monster", kind: "SkeletonGolem", special: true })).toBe(SLAM);
    expect(skillCue({ type: "Monster", kind: "BlackKnight", special: true })).toBe(SLAM);
    expect(HEAVY.shake).toBeLessThan(SLAM.shake);
  });

  it("falls back to a light cue for nothing or an unknown move", () => {
    expect(skillCue(null)).toBe(LIGHT);
    expect(skillCue({ type: "Class", class: "Knight", slot: 9 })).toBe(LIGHT);
  });
});
