import { describe, expect, it } from "vitest";
import type { ClassId } from "../protocol/ClassId";
import type { MonsterKind } from "../protocol/MonsterKind";
// Written by crates/game/tests/motion_fixture.rs: every class's kit as the server sends it.
import motion from "../game/__fixtures__/motion.json";
import type { SkillInfo } from "../protocol/SkillInfo";
import { CLASS_CUES, DEFAULT_CUE, HEAVY, LIGHT, MONSTER_CUES, SLAM, type SkillCue, skillCue } from "./cues";
import { FX_IDS } from "./fx";

const KITS = motion.kits as unknown as Record<ClassId, SkillInfo[]>;
// Monsters whose basic attack is a heavy smash; every special is heavy.
const HEAVY_ATTACKS: MonsterKind[] = ["SkeletonGolem", "OrcBrute", "BlackKnight"];
const CLASSES = Object.keys(CLASS_CUES) as ClassId[];
const KINDS = Object.keys(MONSTER_CUES) as MonsterKind[];

function every(): [string, SkillCue][] {
  const all: [string, SkillCue][] = [];
  for (const cls of CLASSES) CLASS_CUES[cls].forEach((cue, slot) => all.push([`${cls} ${slot}`, cue]));
  for (const kind of KINDS) all.push([`${kind} attack`, MONSTER_CUES[kind].attack], [`${kind} special`, MONSTER_CUES[kind].special]);
  return all;
}

describe("cues", () => {
  it("has a cue for every class slot and every monster move", () => {
    expect(CLASSES).toHaveLength(7);
    for (const cues of Object.values(CLASS_CUES)) expect(cues).toHaveLength(5);
    expect(KINDS).toHaveLength(11);
  });

  it("shakes and telegraphs exactly the moves the server calls heavy", () => {
    for (const cls of CLASSES) {
      CLASS_CUES[cls].forEach((_, slot) => {
        const cue = skillCue({ type: "Class", class: cls, slot });
        const heavy = KITS[cls][slot]!.heavy;
        expect(cue.shake > 0, `${cls} slot ${slot} shake`).toBe(heavy);
        expect(cue.telegraph, `${cls} slot ${slot} telegraph`).toBe(heavy);
      });
    }
    for (const kind of KINDS) {
      const special = skillCue({ type: "Monster", kind, special: true });
      const attack = skillCue({ type: "Monster", kind, special: false });
      expect(special.shake).toBeGreaterThan(0);
      expect(special.telegraph, kind).toBe(true);
      expect(attack.shake > 0, kind).toBe(HEAVY_ATTACKS.includes(kind));
      expect(attack.telegraph, kind).toBe(HEAVY_ATTACKS.includes(kind));
    }
  });

  it("gives the bosses' slams the strongest shake", () => {
    expect(skillCue({ type: "Monster", kind: "SkeletonGolem", special: true }).shake).toBe(SLAM.shake);
    expect(skillCue({ type: "Monster", kind: "BlackKnight", special: true }).shake).toBe(SLAM.shake);
    expect(HEAVY.shake).toBeLessThan(SLAM.shake);
  });

  it("gives every class skill a look of its own", () => {
    const seen = new Map<string, string>();
    for (const cls of CLASSES) {
      for (const slot of [1, 2, 3]) {
        const cue = CLASS_CUES[cls][slot]!;
        const volley = KITS[cls][slot]!.volley;
        const look = [cue.cast, cue.hit, cue.burst, cue.end, volley?.kind ?? "-", volley?.count ?? 0].join("|");
        expect(seen.get(look), `${cls} ${slot}`).toBeUndefined();
        seen.set(look, `${cls} ${slot}`);
      }
    }
  });

  it("swipes for every melee arc and puffs dust for every dodge", () => {
    for (const cls of CLASSES) {
      KITS[cls].forEach((info, slot) => {
        if (info.area?.type === "Arc") expect(CLASS_CUES[cls][slot]!.cast, `${cls} ${slot}`).toBe("swipe");
      });
      expect(CLASS_CUES[cls][4]!.cast).toBe("dodge-dust");
    }
  });

  it("names only effects that exist", () => {
    for (const [name, cue] of every()) {
      for (const fx of [cue.cast, cue.hit, cue.burst, cue.end]) {
        if (fx !== null) expect(FX_IDS, name).toContain(fx);
      }
    }
  });

  it("falls back to a light cue with no looks for nothing or an unknown move", () => {
    expect(skillCue(null)).toBe(DEFAULT_CUE);
    expect(skillCue({ type: "Class", class: "Knight", slot: 9 })).toBe(DEFAULT_CUE);
    expect(DEFAULT_CUE).toMatchObject({ ...LIGHT, telegraph: false, cast: null, hit: null, burst: null });
  });
});
