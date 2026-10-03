import * as THREE from "three";
import { DISTANCE, LOOK_HEIGHT, Orbit, aboveGround, orbitOffset } from "../game/orbit";
import type { WorldData } from "../protocol/WorldData";
import { Heightfield } from "../world/heightfield";
import { updateFade } from "./fade";
import { buildFlowers } from "./flowers";
import { type PropLibrary, buildProps } from "./props";
import { buildTerrain } from "./terrain";
import { buildWater } from "./water";

const SKY = 0x9fd8f5;
const MIN_ZOOM = 0.5;
const MAX_ZOOM = 2;

export interface GameScene {
  scene: THREE.Scene;
  camera: THREE.PerspectiveCamera;
  heightAt(x: number, z: number): number;
  render(timeSeconds: number): void;
  follow(x: number, z: number): void;
  /** Orbit the camera around the player by a mouse movement in pixels. */
  turn(dx: number, dy: number): void;
  /** The camera's heading around the player; 0 looks along -Z. */
  readonly yaw: number;
  /** Where a world point appears on screen, in CSS pixels. */
  toScreen(x: number, y: number, z: number): { x: number; y: number; visible: boolean };
  dispose(): void;
}

export function createScene(canvas: HTMLCanvasElement, world: WorldData, props: PropLibrary): GameScene {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));

  const scene = new THREE.Scene();
  scene.background = new THREE.Color(SKY);
  scene.fog = new THREE.Fog(SKY, 90, 230);
  scene.add(new THREE.HemisphereLight(0xffffff, 0x6b8f4e, 1.2));
  const sun = new THREE.DirectionalLight(0xfff2cc, 1.6);
  sun.position.set(30, 50, 20);
  scene.add(sun);

  const hf = new Heightfield(world);
  const water = buildWater(hf, world);
  scene.add(buildTerrain(hf, world), water.mesh, buildProps(world, hf, props), buildFlowers(world, hf));

  const camera = new THREE.PerspectiveCamera(55, 1, 0.1, 400);
  const orbit = new Orbit();
  let zoom = 1;
  const onWheel = (e: WheelEvent) => {
    e.preventDefault();
    zoom = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom * Math.exp(e.deltaY * 0.001)));
  };
  canvas.addEventListener("wheel", onWheel, { passive: false });

  const resize = () => {
    renderer.setSize(window.innerWidth, window.innerHeight, false);
    camera.aspect = window.innerWidth / window.innerHeight;
    camera.updateProjectionMatrix();
  };
  window.addEventListener("resize", resize);
  resize();

  const bufferSize = new THREE.Vector2();
  const chest = new THREE.Vector3();
  const projected = new THREE.Vector3();

  return {
    scene,
    camera,
    heightAt: (x, z) => hf.heightAt(x, z),
    render: (timeSeconds) => {
      water.update(timeSeconds);
      renderer.render(scene, camera);
    },
    follow: (x, z) => {
      const y = hf.heightAt(x, z);
      const look = y + LOOK_HEIGHT;
      const o = orbitOffset(orbit.yaw, orbit.pitch, DISTANCE * zoom);
      const cx = x + o.x;
      const cz = z + o.z;
      camera.position.set(cx, aboveGround(look + o.y, hf.heightAt(cx, cz)), cz);
      camera.lookAt(x, look, z);
      camera.updateMatrixWorld();
      renderer.getDrawingBufferSize(bufferSize);
      updateFade(camera, bufferSize, chest.set(x, y + 1.2, z));
    },
    turn: (dx, dy) => orbit.turn(dx, dy),
    get yaw() {
      return orbit.yaw;
    },
    toScreen: (x, y, z) => {
      projected.set(x, y, z).project(camera);
      return {
        x: ((projected.x + 1) / 2) * window.innerWidth,
        y: ((1 - projected.y) / 2) * window.innerHeight,
        visible: projected.z < 1 && Math.abs(projected.x) < 1.2 && Math.abs(projected.y) < 1.2,
      };
    },
    dispose: () => {
      window.removeEventListener("resize", resize);
      canvas.removeEventListener("wheel", onWheel);
      renderer.dispose();
    },
  };
}
