import * as THREE from "three";
import type { WorldData } from "../protocol/WorldData";
import type { Heightfield } from "../world/heightfield";

const PETALS = [0xff6f91, 0xffd166, 0xffffff, 0xc77dff, 0xff9f1c, 0x74c0fc];

/** KayKit has a single flower model, so meadow flowers are built here: a stem and a coloured head. */
export function buildFlowers(world: WorldData, hf: Heightfield): THREE.Group {
  const group = new THREE.Group();
  const index = world.models.findIndex((m) => m.name === "proc_flower");
  const placements = world.placements.filter((p) => p.model === index);
  if (placements.length === 0) return group;

  const stemGeometry = new THREE.CylinderGeometry(0.03, 0.03, 0.5, 5).translate(0, 0.25, 0);
  const headGeometry = new THREE.IcosahedronGeometry(0.17, 0).scale(1, 0.6, 1).translate(0, 0.55, 0);
  const stems = new THREE.InstancedMesh(stemGeometry, new THREE.MeshLambertMaterial({ color: 0x3f9a3a }), placements.length);
  const heads = new THREE.InstancedMesh(headGeometry, new THREE.MeshLambertMaterial(), placements.length);

  const matrix = new THREE.Matrix4();
  const rotation = new THREE.Quaternion();
  const up = new THREE.Vector3(0, 1, 0);
  const color = new THREE.Color();
  placements.forEach((p, i) => {
    rotation.setFromAxisAngle(up, p.rot);
    matrix.compose(new THREE.Vector3(p.x, hf.heightAt(p.x, p.z), p.z), rotation, new THREE.Vector3().setScalar(p.scale));
    stems.setMatrixAt(i, matrix);
    heads.setMatrixAt(i, matrix);
    // Pick a petal colour that is stable for this flower.
    heads.setColorAt(i, color.setHex(PETALS[Math.abs(Math.round(p.x * 7 + p.z * 13)) % PETALS.length]));
  });
  group.add(stems, heads);
  return group;
}
