import * as THREE from "three";
import { describe, expect, it } from "vitest";
import type { Area } from "../../protocol/Area";
import { DECAL_CAP, Decals, decalGeometry } from "./decals";

const CIRCLE: Area = { type: "Circle", radius: 2 };
const STYLE = { color: 0xff0000, opacity: 0.8, outlineOnly: false };

function vertices(area: Area) {
  const g = decalGeometry(area);
  const pos = g.getAttribute("position");
  const fill = g.getAttribute("fill");
  const edge = g.getAttribute("edge");
  return Array.from({ length: pos.count }, (_, i) => ({ x: pos.getX(i), z: pos.getZ(i), fill: fill.getX(i), edge: edge.getX(i) }));
}

describe("decalGeometry", () => {
  it("fills an arc from the maker out and measures each point's way to the outline", () => {
    const vs = vertices({ type: "Arc", range: 3, half_angle: 0.9 });
    for (const v of vs) {
      expect(v.fill).toBeCloseTo(Math.hypot(v.x, v.z) / 3, 5);
      expect(v.edge).toBeGreaterThanOrEqual(-1e-6);
      expect(Math.abs(Math.atan2(v.x, v.z))).toBeLessThanOrEqual(0.9 + 1e-6);
    }
    const middle = vs.find((v) => Math.abs(v.x) < 1e-6 && Math.abs(v.z - 1.5) < 1e-6)!;
    expect(middle.edge).toBeCloseTo(Math.min(1.5, 1.5 * Math.sin(0.9)), 5);
    expect(vs.filter((v) => v.fill === 1).every((v) => Math.abs(v.edge) < 1e-6)).toBe(true);
  });

  it("lays a line out along +Z from the maker", () => {
    const vs = vertices({ type: "Line", length: 5, width: 1.5 });
    expect(Math.max(...vs.map((v) => v.z))).toBeCloseTo(5);
    expect(Math.max(...vs.map((v) => Math.abs(v.x)))).toBeCloseTo(0.75);
    const middle = vs.find((v) => Math.abs(v.x) < 1e-6 && Math.abs(v.z - 2.5) < 1e-6)!;
    expect(middle.fill).toBeCloseTo(0.5);
    expect(middle.edge).toBeCloseTo(0.75);
  });

  it("rings a circle all the way round", () => {
    const vs = vertices({ type: "Circle", radius: 4 });
    for (const v of vs) expect(v.edge).toBeCloseTo(4 - Math.hypot(v.x, v.z), 5);
    expect(vs.some((v) => v.z < -3.9)).toBe(true);
  });
});

describe("Decals", () => {
  it(`keeps at most ${DECAL_CAP}, dropping the oldest from the scene`, () => {
    const scene = new THREE.Scene();
    const decals = new Decals(scene, () => 0);
    const first = decals.add(CIRCLE, 0, 0, 0, STYLE);
    for (let i = 0; i < 70; i++) decals.add(CIRCLE, 0, 0, 0, STYLE);
    expect(decals.count).toBe(DECAL_CAP);
    expect(scene.children).toHaveLength(DECAL_CAP);
    expect(first.gone).toBe(true);
  });

  it("fades a decal with a life and then takes it away", () => {
    const scene = new THREE.Scene();
    const decals = new Decals(scene, () => 0);
    const d = decals.add(CIRCLE, 0, 0, 0, STYLE, 0.5);
    decals.update(0.25);
    expect(d.mesh.material.uniforms.uOpacity!.value).toBeCloseTo(0.4);
    decals.update(0.3);
    expect(decals.count).toBe(0);
    expect(scene.children).toHaveLength(0);
  });

  it("takes away a decal its owner removed", () => {
    const scene = new THREE.Scene();
    const decals = new Decals(scene, () => 0);
    decals.add(CIRCLE, 0, 0, 0, STYLE).remove();
    decals.update(0.016);
    expect(decals.count).toBe(0);
  });

  it("drapes over the ground wherever it is placed", () => {
    const scene = new THREE.Scene();
    // Ground rising 0.1 m for every metre east.
    const decals = new Decals(scene, (x) => x * 0.1);
    const d = decals.add({ type: "Line", length: 4, width: 1 }, 10, 0, Math.PI / 2, STYLE);
    const pos = d.mesh.geometry.getAttribute("position");
    d.mesh.updateMatrixWorld();
    for (let i = 0; i < pos.count; i++) {
      const world = new THREE.Vector3(pos.getX(i), pos.getY(i), pos.getZ(i)).applyMatrix4(d.mesh.matrixWorld);
      expect(world.y).toBeCloseTo(world.x * 0.1 + 0.05, 4);
    }
  });
});
