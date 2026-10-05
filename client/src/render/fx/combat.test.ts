import { describe, expect, it } from "vitest";
import { skillCue } from "../../feel/cues";
import type { FxId } from "../../feel/fx";
import { type DamageEvent, HIT } from "../../feel/hits";
import { OWN_OUTLINE, RELEASE_FLASH_SECONDS, TELEGRAPH_RED } from "../../feel/telegraph";
import type { Area } from "../../protocol/Area";
import type { SkillRef } from "../../protocol/SkillRef";
import { FLAG } from "../../ui/status";
import type { EntityView } from "../entityView";
import { type Actor, CombatFx, END_DELAY } from "./combat";
import type { DecalStyle } from "./decals";
import type { EmitAt, FxOutput, Mark } from "./kit";

class FakeMark implements Mark {
  readonly area: Area;
  readonly style: DecalStyle;
  x: number;
  z: number;
  facing: number;
  progress = 0;
  flashLevel = 0;
  strength = 1;
  removed = false;

  constructor(area: Area, x: number, z: number, facing: number, style: DecalStyle) {
    this.area = area;
    this.x = x;
    this.z = z;
    this.facing = facing;
    this.style = style;
  }

  place(x: number, z: number, facing: number): void {
    this.x = x;
    this.z = z;
    this.facing = facing;
  }

  fill(progress: number): void {
    this.progress = progress;
  }

  flash(level: number): void {
    this.flashLevel = level;
  }

  setOpacity(strength: number): void {
    this.strength = strength;
  }

  remove(): void {
    this.removed = true;
  }
}

class FakeOut implements FxOutput {
  played: [FxId, EmitAt][] = [];
  marks: FakeMark[] = [];

  play(id: FxId, at: EmitAt): void {
    this.played.push([id, at]);
  }

  mark(area: Area, x: number, z: number, facing: number, style: DecalStyle): Mark {
    const mark = new FakeMark(area, x, z, facing, style);
    this.marks.push(mark);
    return mark;
  }
}

const ME = 1;
const GOLEM = 2;
const VICTIM = 3;
const SLAM: SkillRef = { type: "Monster", kind: "SkeletonGolem", special: true };
const SMASH: SkillRef = { type: "Monster", kind: "SkeletonGolem", special: false };
const FROST: SkillRef = { type: "Class", class: "Mage", slot: 2 };
const CIRCLE: Area = { type: "Circle", radius: 5 };
const ARC: Area = { type: "Arc", range: 3.8, half_angle: 1 };

function setup() {
  const tints: [number, number][] = [];
  const actor = (x: number, z: number): Actor => ({
    x,
    z,
    flags: 0,
    view: { tint: (color: number, seconds: number) => tints.push([color, seconds]) } as unknown as EntityView,
  });
  const actors = new Map<number, Actor>([
    [ME, actor(0, 0)],
    [GOLEM, actor(10, 0)],
    [VICTIM, actor(12, 0)],
  ]);
  const out = new FakeOut();
  const fx = new CombatFx(out, {
    me: ME,
    actor: (id) => actors.get(id),
    ids: () => actors.keys(),
    truth: (id) => actors.get(id) ?? null,
  });
  return { out, fx, actors, tints };
}

function damage(over: Partial<DamageEvent>): DamageEvent {
  return { type: "Damage", target: VICTIM, attacker: GOLEM, source: SMASH, flags: 0, amount: 10, x: 12, z: 0, ...over };
}

describe("CombatFx", () => {
  it("draws a red telegraph for someone else's heavy move and keeps it under them", () => {
    const { out, fx, actors } = setup();
    fx.action(GOLEM, SLAM, 0.8, CIRCLE, 0, 0);
    const mark = out.marks[0]!;
    expect(mark.style.color).toBe(TELEGRAPH_RED);
    expect(mark.area).toEqual(CIRCLE);
    fx.update(0.4);
    expect(mark.progress).toBeCloseTo(0.5);
    actors.get(GOLEM)!.x = 11;
    fx.update(0.6);
    expect(mark.x).toBe(11);
    expect(out.played).toEqual([]);
  });

  it("flashes on release, plays the cast there, then clears", () => {
    const { out, fx } = setup();
    fx.action(GOLEM, SMASH, 0.7, ARC, 0.5, 0);
    fx.update(0.7);
    const mark = out.marks[0]!;
    expect(mark.flashLevel).toBe(1);
    expect(out.played).toEqual([["swipe", { x: 10, z: 0, facing: 0.5, area: ARC }]]);
    fx.update(0.7 + RELEASE_FLASH_SECONDS + 0.01);
    expect(mark.removed).toBe(true);
  });

  it("outlines the player's own heavy move in white", () => {
    const { out, fx } = setup();
    fx.action(ME, { type: "Class", class: "Knight", slot: 2 }, 0.3, { type: "Circle", radius: 3.6 }, 0, 0);
    expect(out.marks[0]!.style).toMatchObject({ color: OWN_OUTLINE, outlineOnly: true });
  });

  it("draws no telegraph for a basic attack or a shot", () => {
    const { out, fx } = setup();
    fx.action(ME, { type: "Class", class: "Knight", slot: 0 }, 0.25, ARC, 0, 0);
    fx.action(GOLEM, { type: "Class", class: "Mage", slot: 1 }, 0.4, null, 0, 0);
    expect(out.marks).toEqual([]);
  });

  it("a stun before release takes the telegraph and the cast away", () => {
    const { out, fx, actors } = setup();
    fx.action(GOLEM, SMASH, 0.7, ARC, 0, 0);
    actors.get(GOLEM)!.flags = FLAG.stunned;
    fx.update(0.3);
    actors.get(GOLEM)!.flags = 0;
    fx.update(1);
    expect(out.marks[0]!.removed).toBe(true);
    expect(out.played).toEqual([]);
  });

  it("forgets a maker that leaves", () => {
    const { out, fx, actors } = setup();
    fx.action(GOLEM, SMASH, 0.7, ARC, 0, 0);
    actors.delete(GOLEM);
    fx.update(1);
    expect(out.marks[0]!.removed).toBe(true);
    expect(out.played).toEqual([]);
  });

  it("a refused press drops what it was going to show", () => {
    const { out, fx } = setup();
    fx.action(ME, FROST, 0.2, CIRCLE, 0, 0);
    fx.cancel(ME);
    fx.update(1);
    expect(out.marks[0]!.removed).toBe(true);
    expect(out.played).toEqual([]);
  });

  it("plays a burst's effect by the move that made it, sized by its radius", () => {
    const { out, fx } = setup();
    fx.burst({ type: "Burst", owner: 7, source: FROST, x: 3, z: 4, radius: 5 });
    expect(out.played).toEqual([["frost-ring", { x: 3, z: 4, facing: 0, radius: 5 }]]);
  });

  it("plays a hit's effect on the target, facing away from the attacker, and tints for frost", () => {
    const { out, fx, tints } = setup();
    fx.hit(damage({ source: FROST }));
    expect(out.played).toEqual([["frost-hit", { x: 12, z: 0, facing: Math.PI / 2 }]]);
    expect(tints).toEqual([[skillCue(FROST).tint!.color, skillCue(FROST).tint!.seconds]]);
  });

  it("greys a blocked or absorbed hit and does not tint it", () => {
    const { out, fx, tints } = setup();
    fx.hit(damage({ source: FROST, flags: HIT.blocked }));
    fx.hit(damage({ source: { type: "Class", class: "Ranger", slot: 0 }, flags: HIT.blocked, amount: 0 }));
    expect(out.played.map(([id]) => id)).toEqual(["hit-block", "hit-block"]);
    expect(tints).toEqual([]);
  });

  it("plays a blink at both ends: where the mage left and where it is drawn after", () => {
    const { out, fx, actors } = setup();
    fx.action(GOLEM, { type: "Class", class: "Mage", slot: 3 }, 0, null, 0, 0);
    fx.update(0);
    actors.get(GOLEM)!.z = 9;
    fx.update(END_DELAY);
    expect(out.played).toEqual([
      ["blink", { x: 10, z: 0, facing: 0, area: null }],
      ["blink", { x: 10, z: 9, facing: 0 }],
    ]);
  });

  it("celebrates a level-up where the fighter stands and a respawn where it rises", () => {
    const { out, fx } = setup();
    fx.levelUp(GOLEM);
    fx.respawned(4, 5);
    expect(out.played).toEqual([
      ["level-up", { x: 10, z: 0, facing: 0 }],
      ["respawn", { x: 4, z: 5, facing: 0 }],
    ]);
  });

  it("lays dust along a dash, from where the body is drawn", () => {
    const { out, fx, actors } = setup();
    fx.update(0, 0.05);
    actors.get(GOLEM)!.z = 1.25;
    fx.update(0.05, 0.05);
    const dust = out.played.filter(([id]) => id === "dash-dust").map(([, at]) => at.z);
    expect(dust).toEqual([0, expect.closeTo(0.4), expect.closeTo(0.8), expect.closeTo(1.2)]);
  });

  it("plays an instant move's cast where the maker was when it pressed, though it has already moved", () => {
    const { out, fx, actors } = setup();
    fx.action(ME, { type: "Class", class: "Mage", slot: 3 }, 0, null, 0, 0);
    // The player's own blink is predicted in the same step that starts it.
    actors.get(ME)!.z = 9;
    fx.update(0);
    expect(out.played[0]).toEqual(["blink", { x: 0, z: 0, facing: 0, area: null }]);
  });
});
