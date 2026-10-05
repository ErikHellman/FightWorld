import * as THREE from "three";
import { describe, expect, it } from "vitest";
import type { FxId } from "../../feel/fx";
import { FxKit } from "./kit";

describe("FxKit", () => {
  it("spawns a recipe's particles where it is played", () => {
    const kit = new FxKit(new THREE.Scene(), () => 0);
    kit.play("hit-blade", { x: 1, z: 2, facing: 0 });
    expect(kit.glow.alive(kit.time)).toBe(10);
  });

  it("falls back to the shared ring for an effect it does not know", () => {
    const kit = new FxKit(new THREE.Scene(), () => 0);
    kit.play("no-such-effect" as FxId, { x: 0, z: 0, facing: 0 });
    expect(kit.decals.count).toBe(1);
  });

  it("lets every piece go in time", () => {
    const kit = new FxKit(new THREE.Scene(), () => 0);
    kit.play("hit-blade", { x: 0, z: 0, facing: 0 });
    kit.fallback({ x: 0, z: 0, facing: 0 });
    for (let i = 0; i < 120; i++) kit.update(1 / 60, new THREE.PerspectiveCamera(), 800);
    expect(kit.glow.alive(kit.time)).toBe(0);
    expect(kit.decals.count).toBe(0);
  });
});
