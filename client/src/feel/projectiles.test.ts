import { describe, expect, it } from "vitest";
import type { ProjectileKind } from "../protocol/ProjectileKind";
import { FX_IDS } from "./fx";
import { PROJECTILE_CUES } from "./projectiles";

const KINDS: ProjectileKind[] = ["Arrow", "Pellet", "Bolt", "Fireball", "Thorn", "Knife", "Bomb", "Roots", "TurretShot"];

describe("projectile cues", () => {
  it("has a cue with an impact for every kind of projectile", () => {
    expect(Object.keys(PROJECTILE_CUES).sort()).toEqual([...KINDS].sort());
    for (const kind of KINDS) expect(FX_IDS).toContain(PROJECTILE_CUES[kind].impact);
  });

  it("flies arrows as the bow arrow with a thin trail", () => {
    const arrow = PROJECTILE_CUES.Arrow;
    expect(arrow.look).toMatchObject({ type: "model", name: "arrow_bow" });
    expect(arrow.trail!.width).toBeLessThanOrEqual(0.08);
  });

  it("makes bolts and fireballs glow with trails", () => {
    for (const kind of ["Bolt", "Fireball"] as const) {
      expect(PROJECTILE_CUES[kind].look.type).toBe("glow");
      expect(PROJECTILE_CUES[kind].trail).not.toBeNull();
    }
  });

  it("spins knives", () => {
    expect(PROJECTILE_CUES.Knife.spin).toBeGreaterThan(0);
  });

  it("bursts every kind that explodes, and the turret flashes at the muzzle", () => {
    for (const kind of ["Bomb", "Fireball", "Roots"] as const) expect(PROJECTILE_CUES[kind].burst).not.toBeNull();
    expect(PROJECTILE_CUES.TurretShot.launch).toBe("muzzle-flash");
  });
});
