import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { Trails } from "./trails";

describe("Trails", () => {
  it("draws a ribbon through the points it is given and fades it once released", () => {
    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera();
    camera.position.set(0, 10, -10);
    const trails = new Trails(scene);
    const ribbon = trails.add(0xffffff, 0.2, 0.5);
    for (let z = 0; z < 3; z++) ribbon.push(new THREE.Vector3(0, 1, z));
    trails.update(0.016, camera);
    expect(ribbon.mesh.geometry.drawRange.count).toBe(12);
    ribbon.release();
    trails.update(0.3, camera);
    expect(trails.count).toBe(0);
    expect(scene.children).toHaveLength(0);
  });
});
