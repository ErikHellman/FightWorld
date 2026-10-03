import * as THREE from "three";
import type { WorldData } from "../protocol/WorldData";
import { inRoom } from "../world/tavern";

const WARM = 0xffb066;
/** Lanterns hang this high on a building's walls. */
const LANTERN_HEIGHT = 2.2;
const LANTERNS_PER_BUILDING = 3;
/** Real lights are costly, so only the buildings nearest the player get one. */
const LIGHTS = 4;
const LIGHT_HEIGHT = 3.2;
const LIGHT_STRENGTH = 55;
const LIGHT_REACH = 26;

export interface NightLights {
  group: THREE.Group;
  /** `night` is 0 by day and 1 in the dark; the lights gather around (x, z). */
  update(night: number, x: number, z: number): void;
}

function glowTexture(): THREE.Texture {
  const size = 64;
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  const context = canvas.getContext("2d")!;
  const gradient = context.createRadialGradient(size / 2, size / 2, 0, size / 2, size / 2, size / 2);
  gradient.addColorStop(0, "rgba(255,255,255,1)");
  gradient.addColorStop(0.3, "rgba(255,255,255,0.55)");
  gradient.addColorStop(1, "rgba(255,255,255,0)");
  context.fillStyle = gradient;
  context.fillRect(0, 0, size, size);
  return new THREE.CanvasTexture(canvas);
}

/** Lanterns that glow on every building after dark, and warm light around the nearest ones. */
export function buildNightLights(world: WorldData, heightAt: (x: number, z: number) => number): NightLights {
  const group = new THREE.Group();
  const buildings = world.placements.filter((p) => {
    const name = world.models[p.model]?.name ?? "";
    return name.startsWith("building_") && p.collider > 0 && !inRoom(world.tavern, p.x, p.z);
  });

  const positions: number[] = [];
  for (const b of buildings) {
    for (let i = 0; i < LANTERNS_PER_BUILDING; i++) {
      const angle = b.rot + (i / LANTERNS_PER_BUILDING) * Math.PI * 2;
      const x = b.x + Math.sin(angle) * (b.collider + 0.2);
      const z = b.z + Math.cos(angle) * (b.collider + 0.2);
      positions.push(x, heightAt(b.x, b.z) + LANTERN_HEIGHT, z);
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  const glow = new THREE.PointsMaterial({
    map: glowTexture(),
    color: WARM,
    size: 5,
    transparent: true,
    opacity: 0,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
    fog: false,
  });
  const lanterns = new THREE.Points(geometry, glow);
  lanterns.visible = false;
  group.add(lanterns);

  // Always in the scene, dark by day: adding and removing lights would rebuild every material.
  const lights = Array.from({ length: LIGHTS }, () => {
    const light = new THREE.PointLight(WARM, 0, LIGHT_REACH, 2);
    group.add(light);
    return light;
  });

  return {
    group,
    update: (night, x, z) => {
      lanterns.visible = night > 0.02;
      glow.opacity = night;
      if (night <= 0.02) {
        for (const light of lights) light.intensity = 0;
        return;
      }
      const nearest = buildings
        .map((b) => ({ b, d: Math.hypot(b.x - x, b.z - z) }))
        .sort((a, b) => a.d - b.d)
        .slice(0, LIGHTS);
      lights.forEach((light, i) => {
        const near = nearest[i];
        if (!near) {
          light.intensity = 0;
          return;
        }
        // On the side of the building the player is on, so its walls and the ground there are lit.
        const reach = (near.b.collider + 1) / Math.max(near.d, 1e-3);
        const lx = near.b.x + (x - near.b.x) * Math.min(1, reach);
        const lz = near.b.z + (z - near.b.z) * Math.min(1, reach);
        light.position.set(lx, heightAt(near.b.x, near.b.z) + LIGHT_HEIGHT, lz);
        light.intensity = LIGHT_STRENGTH * night;
      });
    },
  };
}
