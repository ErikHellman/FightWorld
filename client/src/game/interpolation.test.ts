import { describe, expect, it } from "vitest";
import { SnapshotBuffer, lerpAngle } from "./interpolation";

const s = (t: number, x: number, facing = 0, moving = false) => ({ t, x, z: 0, facing, moving });

describe("lerpAngle", () => {
  it("takes the short way across the ±π seam", () => {
    expect(Math.abs(lerpAngle(3, -3, 0.5))).toBeGreaterThan(3);
  });
});

describe("SnapshotBuffer", () => {
  it("clear forgets old samples", () => {
    const buffer = new SnapshotBuffer();
    buffer.push(s(0, 0));
    buffer.push(s(50, 1));
    buffer.clear();
    expect(buffer.sample(1000)).toBeNull();
    buffer.push(s(5000, 90));
    // Back in view far away: it is drawn there, not somewhere between the old and the new spot.
    expect(buffer.sample(4900)?.x).toBe(90);
  });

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
