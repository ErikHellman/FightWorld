import * as THREE from "three";
import type { WorldData } from "../protocol/WorldData";
import type { Heightfield } from "../world/heightfield";
import { distToCreeks, smoothstep } from "../world/math";

const GRASS = new THREE.Color(0x7ec850);
const GRASS_DARK = new THREE.Color(0x6bb544);
const SAND = new THREE.Color(0xd8c489);
const FOREST_FLOOR = new THREE.Color(0x4e9440);

/** The ground: one mesh with a vertex per height sample, tinted by what is nearby. */
export function buildTerrain(hf: Heightfield, world: WorldData): THREE.Mesh {
  const n = hf.size;
  const extent = (n - 1) * hf.cell;
  const geometry = new THREE.PlaneGeometry(extent, extent, n - 1, n - 1);
  geometry.rotateX(-Math.PI / 2);
  // The plane is centred on the origin; shift it if the grid is not.
  geometry.translate(hf.origin + extent / 2, 0, hf.origin + extent / 2);

  const position = geometry.attributes.position as THREE.BufferAttribute;
  const colors = new Float32Array(n * n * 3);
  const color = new THREE.Color();
  for (let iz = 0; iz < n; iz++) {
    for (let ix = 0; ix < n; ix++) {
      const i = iz * n + ix;
      const x = position.getX(i);
      const z = position.getZ(i);
      position.setY(i, hf.at(ix, iz));

      const patch = 0.5 + 0.5 * Math.sin(x * 0.13 + Math.sin(z * 0.09) * 2) * Math.cos(z * 0.11);
      color.copy(GRASS).lerp(GRASS_DARK, patch * 0.7);
      color.lerp(SAND, 1 - smoothstep(2.5, 6.5, distToCreeks(world.creeks, x, z)));
      color.lerp(FOREST_FLOOR, smoothstep(world.radius - 2, world.radius + 8, Math.hypot(x, z)));
      color.toArray(colors, i * 3);
    }
  }
  geometry.setAttribute("color", new THREE.BufferAttribute(colors, 3));
  geometry.computeVertexNormals();
  return new THREE.Mesh(geometry, new THREE.MeshLambertMaterial({ vertexColors: true }));
}
