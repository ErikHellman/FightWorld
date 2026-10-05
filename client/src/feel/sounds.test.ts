import { describe, expect, it } from "vitest";
import { SOUND_IDS } from "../audio/ids";
import { MONSTER_MOVES } from "../gallery/moves";
// Written by crates/game/tests/motion_fixture.rs: every class's kit as the server sends it.
import motion from "../game/__fixtures__/motion.json";
import type { ClassId } from "../protocol/ClassId";
import type { MonsterKind } from "../protocol/MonsterKind";
import type { SkillInfo } from "../protocol/SkillInfo";
import {
  CLASS_SOUNDS,
  DEFAULT_SOUND,
  MONSTER_SOUNDS,
  type MoveSound,
  PROJECTILE_SOUNDS,
  STATUS_SOUNDS,
  STEP_SOUNDS,
  type VoiceLine,
  moveSound,
  voiceSound,
} from "./sounds";

const KITS = motion.kits as unknown as Record<ClassId, SkillInfo[]>;
const CLASSES = Object.keys(CLASS_SOUNDS) as ClassId[];
const KINDS = Object.keys(MONSTER_SOUNDS) as MonsterKind[];
const LINES: VoiceLine[] = ["aggro", "attack", "death"];
const named = (s: MoveSound) => [s.windup, s.release, s.impact, s.burst];

describe("sound cues", () => {
  it("has sounds for every class slot and every monster", () => {
    expect(CLASSES).toHaveLength(7);
    for (const kit of Object.values(CLASS_SOUNDS)) expect(kit).toHaveLength(5);
    expect(KINDS).toHaveLength(11);
  });

  it("sounds every class move as it starts or goes off, and every hit it can land", () => {
    for (const cls of CLASSES) {
      KITS[cls].forEach((info, slot) => {
        const s = CLASS_SOUNDS[cls][slot]!;
        expect(s.windup ?? s.release, `${cls} ${info.name}`).not.toBeNull();
        // A dodge is a dash with an area, but it never hits.
        if (slot < 4 && (info.area || info.volley)) expect(s.impact, `${cls} ${info.name}`).not.toBeNull();
      });
    }
  });

  it("sounds every monster move there is", () => {
    for (const kind of KINDS) {
      const { attack, special } = MONSTER_SOUNDS[kind];
      expect(attack.release, kind).not.toBeNull();
      expect(attack.impact, kind).not.toBeNull();
      if (MONSTER_MOVES[kind].special) {
        expect(special.windup ?? special.release ?? special.burst, `${kind} special`).not.toBeNull();
        expect(special.impact, `${kind} special`).not.toBeNull();
      }
    }
  });

  it("gives every monster a voice for each line", () => {
    for (const kind of KINDS) for (const line of LINES) expect(SOUND_IDS, `${kind} ${line}`).toContain(voiceSound(kind, line));
  });

  it("names only sounds that exist", () => {
    const all = [
      ...CLASSES.flatMap((cls) => CLASS_SOUNDS[cls].flatMap(named)),
      ...KINDS.flatMap((kind) => [...named(MONSTER_SOUNDS[kind].attack), ...named(MONSTER_SOUNDS[kind].special)]),
      ...Object.values(PROJECTILE_SOUNDS).flatMap((p) => [p.launch, p.land, p.burst]),
      ...Object.values(STATUS_SOUNDS),
      ...Object.values(STEP_SOUNDS),
    ];
    for (const id of all) if (id) expect(SOUND_IDS).toContain(id);
  });

  it("falls back to silence and the generic thud for nothing or an unknown move", () => {
    expect(moveSound(null)).toBe(DEFAULT_SOUND);
    expect(moveSound({ type: "Class", class: "Knight", slot: 9 })).toBe(DEFAULT_SOUND);
    expect(DEFAULT_SOUND).toEqual({ windup: null, release: null, impact: "hit.blunt", burst: null });
  });
});
