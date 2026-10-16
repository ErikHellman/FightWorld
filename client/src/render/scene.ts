import * as THREE from "three";
import type { DrawReading } from "../game/frameStats";
import { DISTANCE, LOOK_HEIGHT, Orbit, aboveGround, orbitOffset, roomFit } from "../game/orbit";
import type { WorldData } from "../protocol/WorldData";
import { deckHeight } from "../world/bridges";
import { Heightfield } from "../world/heightfield";
import { cryptBox, cryptRoom } from "../world/crypt";
import { inRoom } from "../world/tavern";
import { buildBridges } from "./bridges";
import { buildCrypt } from "./crypt";
import type { EntityView } from "./entityView";
import { updateFade } from "./fade";
import { buildFlowers } from "./flowers";
import { GRAPHICS, type Quality, pixelRatioFor } from "./graphics";
import { buildNightLights } from "./nightLights";
import { type PropLibrary, buildProps } from "./props";
import { buildRain } from "./rain";
import { type SkyLook, skyAt } from "./sky";
import { buildTavern } from "./tavern";
import { buildTerrain } from "./terrain";
import { buildWater } from "./water";

const INDOORS = 0x1d140d;
/** The Crypt is colder and darker than the tavern. */
const CRYPT_DARK = 0x07090d;
const MIN_ZOOM = 0.5;
const MAX_ZOOM = 2;
/** The tavern's and the Crypt's floors are flat, far from any terrain. */
const FLOOR_Y = 0;
/** How far the camera keeps from a room's walls. */
const CAMERA_MARGIN = 0.8;

export interface GameScene {
  scene: THREE.Scene;
  camera: THREE.PerspectiveCamera;
  heightAt(x: number, z: number): number;
  render(timeSeconds: number): void;
  follow(x: number, z: number, shake?: { x: number; y: number }): void;
  /** Orbit the camera around the player by a mouse movement in pixels. */
  turn(dx: number, dy: number): void;
  /** The camera's heading around the player; 0 looks along -Z. */
  readonly yaw: number;
  /** Turn the camera to a heading, as when stepping through a door. */
  setYaw(yaw: number): void;
  /** A dark, warmly lit look for inside the tavern (colder and darker in the Crypt), or the open sky outside. */
  setIndoors(on: boolean, crypt?: boolean): void;
  /** How the open sky looks now, and how hard it rains, from 0 to 1. */
  setSky(look: SkyLook, rain: number): void;
  /** Where a world point appears on screen, in CSS pixels. */
  toScreen(x: number, y: number, z: number): { x: number; y: number; visible: boolean };
  /** What the renderer drew in its last frame, and what it holds. */
  drawStats(): DrawReading;
  /** Draw at another quality from the next frame; smoothed edges change only on the next load. */
  setQuality(quality: Quality): void;
  /** Device pixels drawn per CSS pixel. */
  readonly pixelRatio: number;
  dispose(): void;
}

export function createScene(
  canvas: HTMLCanvasElement,
  world: WorldData,
  props: PropLibrary,
  innkeeper: EntityView,
  quality: Quality,
): GameScene {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: GRAPHICS[quality].antialias });

  const scene = new THREE.Scene();
  // Noon on a clear day, until the server says what time it is.
  let look = skyAt(0, { dawn: 0, day: 1, dusk: 0, night: 0 }, 0);
  const noon = look.sun + look.ambient;
  let rain = 0;
  let indoors = false;
  let underground = false;
  const background = new THREE.Color(look.sky);
  const outdoorFog = new THREE.Fog(look.sky, GRAPHICS[quality].fogNear, GRAPHICS[quality].fogFar);
  const indoorFog = new THREE.Fog(INDOORS, 30, 70);
  const cryptFog = new THREE.Fog(CRYPT_DARK, 18, 50);
  scene.background = background;
  scene.fog = outdoorFog;
  const hemisphere = new THREE.HemisphereLight(0xffffff, 0x6b8f4e, look.ambient);
  scene.add(hemisphere);
  const sun = new THREE.DirectionalLight(look.sunColor, look.sun);
  sun.position.set(30, 50, 20);
  scene.add(sun);

  const hf = new Heightfield(world);
  // What stands on a bridge stands on its deck.
  const heightAt = (x: number, z: number) =>
    inRoom(world.tavern, x, z) || cryptRoom(world.crypt, x, z) !== null
      ? FLOOR_Y
      : (deckHeight(world.bridges, x, z) ?? hf.heightAt(x, z));
  const water = buildWater(hf, world);
  const tavern = buildTavern(world.tavern, props, innkeeper);
  const crypt = buildCrypt(world.crypt, props, heightAt);
  scene.add(
    buildTerrain(hf, world),
    water.mesh,
    buildProps(world, heightAt, props),
    buildFlowers(world, heightAt),
    buildBridges(world, props),
    tavern.group,
    crypt.room,
    crypt.door,
  );
  const rainfall = buildRain();
  const nightLights = buildNightLights(world, heightAt);
  scene.add(rainfall.object, nightLights.group);
  /** Where the player is, for what gathers around them. */
  const focus = new THREE.Vector3();

  const applySky = () => {
    background.setHex(indoors ? (underground ? CRYPT_DARK : INDOORS) : look.sky);
    outdoorFog.color.setHex(look.sky);
    scene.fog = indoors ? (underground ? cryptFog : indoorFog) : outdoorFog;
    hemisphere.intensity = indoors ? (underground ? 0.25 : 0.45) : look.ambient;
    sun.intensity = indoors ? (underground ? 0.12 : 0.35) : look.sun;
    sun.color.setHex(indoors ? (underground ? 0x9fb8ff : 0xfff2cc) : look.sunColor);
    water.setLight(Math.min(1, 0.25 + (0.75 * (look.sun + look.ambient)) / noon));
  };

  const camera = new THREE.PerspectiveCamera(55, 1, 0.1, GRAPHICS[quality].drawDistance);
  const orbit = new Orbit();
  let zoom = 1;
  const onWheel = (e: WheelEvent) => {
    e.preventDefault();
    zoom = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom * Math.exp(e.deltaY * 0.001)));
  };
  canvas.addEventListener("wheel", onWheel, { passive: false });

  const resize = () => {
    // The ratio follows the screen too: a window dragged to another monitor may change it.
    renderer.setPixelRatio(pixelRatioFor(quality, window.devicePixelRatio));
    renderer.setSize(window.innerWidth, window.innerHeight, false);
    camera.aspect = window.innerWidth / window.innerHeight;
    camera.updateProjectionMatrix();
  };
  window.addEventListener("resize", resize);
  resize();

  const bufferSize = new THREE.Vector2();
  const chest = new THREE.Vector3();
  const projected = new THREE.Vector3();
  let lastRender = 0;

  return {
    scene,
    camera,
    heightAt,
    render: (timeSeconds) => {
      water.update(timeSeconds);
      const dt = lastRender === 0 ? 0 : timeSeconds - lastRender;
      tavern.update(dt);
      lastRender = timeSeconds;
      // The room is under a roof, far from any building's lantern.
      rainfall.update(dt, indoors ? 0 : rain, focus.x, focus.y, focus.z);
      nightLights.update(indoors ? 0 : look.night, focus.x, focus.z);
      renderer.render(scene, camera);
    },
    follow: (x, z, shake) => {
      const y = heightAt(x, z);
      focus.set(x, y, z);
      const look = y + LOOK_HEIGHT;
      const o = orbitOffset(orbit.yaw, orbit.pitch, DISTANCE * zoom);
      const slot = cryptRoom(world.crypt, x, z);
      crypt.show(slot);
      const room = inRoom(world.tavern, x, z) ? world.tavern : slot !== null ? cryptBox(world.crypt, slot) : null;
      const fit = room ? roomFit(room, x, z, o.x, o.z, CAMERA_MARGIN) : 1;
      const cx = x + o.x * fit;
      const cz = z + o.z * fit;
      camera.position.set(cx, aboveGround(look + o.y * fit, heightAt(cx, cz)), cz);
      camera.lookAt(x, look, z);
      if (shake) {
        // Along the camera's own right and up, so the view jolts without turning.
        camera.translateX(shake.x);
        camera.translateY(shake.y);
      }
      camera.updateMatrixWorld();
      renderer.getDrawingBufferSize(bufferSize);
      updateFade(camera, bufferSize, chest.set(x, y + 1.2, z));
    },
    turn: (dx, dy) => orbit.turn(dx, dy),
    get yaw() {
      return orbit.yaw;
    },
    setYaw: (yaw) => {
      orbit.yaw = yaw;
    },
    setIndoors: (on, below = false) => {
      indoors = on;
      underground = on && below;
      applySky();
    },
    setSky: (next, raining) => {
      look = next;
      rain = raining;
      applySky();
    },
    toScreen: (x, y, z) => {
      projected.set(x, y, z).project(camera);
      return {
        x: ((projected.x + 1) / 2) * window.innerWidth,
        y: ((1 - projected.y) / 2) * window.innerHeight,
        visible: projected.z < 1 && Math.abs(projected.x) < 1.2 && Math.abs(projected.y) < 1.2,
      };
    },
    drawStats: () => ({
      calls: renderer.info.render.calls,
      triangles: renderer.info.render.triangles,
      programs: renderer.info.programs?.length ?? 0,
      geometries: renderer.info.memory.geometries,
      textures: renderer.info.memory.textures,
    }),
    setQuality: (next) => {
      quality = next;
      const look = GRAPHICS[next];
      outdoorFog.near = look.fogNear;
      outdoorFog.far = look.fogFar;
      camera.far = look.drawDistance;
      resize();
    },
    get pixelRatio() {
      return renderer.getPixelRatio();
    },
    dispose: () => {
      window.removeEventListener("resize", resize);
      canvas.removeEventListener("wheel", onWheel);
      renderer.dispose();
    },
  };
}
