import { describe, expect, it } from "vitest";
import { SnapshotBuffer, lerpAngle } from "./interpolation";

const s = (t: number, x: number, facing = 0, moving = false) => ({ t, x, z: 0, facing, moving });

describe("lerpAngle", () => {
  it("takes the short way across the ±π seam", () => {
    expect(Math.abs(lerpAngle(3, -3, 0.5))).toBeGreaterThan(3);
  });
});

describe("SnapshotBuffer", () => {
  it("returns null when empty", () => {
    expect(new SnapshotBuffer().sample(10)).toBeNull();
  });

  it("interpolates between surrounding samples", () => {
    const b = new SnapshotBuffer();
    b.push(s(100, 0));
    b.push(s(200, 10, 0, true));
    const r = b.sample(150)!;
    expect(r.x).toBeCloseTo(5);
    expect(r.moving).toBe(true);
  });

  it("clamps to the oldest and newest samples", () => {
    const b = new SnapshotBuffer();
    b.push(s(100, 0));
    b.push(s(200, 10));
    expect(b.sample(50)!.x).toBe(0);
    expect(b.sample(900)!.x).toBe(10);
  });

  it("keeps a bounded history", () => {
    const b = new SnapshotBuffer();
    for (let i = 0; i < 100; i++) b.push(s(i, i));
    expect(b.sample(0)!.x).toBe(80);
  });
});
