import type { WorldData } from "../protocol/WorldData";
import { Heightfield } from "../world/heightfield";
import { cryptRoom } from "../world/crypt";
import { inRoom } from "../world/tavern";

export type MapMode = "small" | "large" | "hidden";

const SIZES: Record<MapMode, number> = { small: 168, large: 360, hidden: 0 };
/** Pixels across the picture of the land, drawn once. */
const BASE = 512;
/** The land is coloured in blocks of this many pixels. */
const BLOCK = 4;
/** The map shows this far beyond the world's edge, into the forest. */
const FOREST_SHOWN = 14;

export function nextMode(mode: MapMode): MapMode {
  return mode === "small" ? "large" : mode === "large" ? "hidden" : "small";
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** Where a world position lies on a square map `size` across showing `extent` each way; north (-Z) is up. */
export function toMap(x: number, z: number, extent: number, size: number): { x: number; y: number } {
  const scale = size / (2 * extent);
  return { x: clamp((x + extent) * scale, 0, size), y: clamp((z + extent) * scale, 0, size) };
}

export interface Dot {
  x: number;
  z: number;
  monster: boolean;
  /** A member of the viewer's party. */
  ally?: boolean;
  /** The champion abroad: drawn large, wherever it is. */
  champion?: boolean;
}

export interface Minimap {
  /** Draws the map with the player at (x, z) looking along (dirX, dirZ), and whoever else is near; hidden in the tavern and the Crypt. */
  draw(x: number, z: number, dirX: number, dirZ: number, dots: Dot[]): void;
  /** Small, large, hidden, and round again. */
  cycle(): void;
  dispose(): void;
}

/** The land, its creeks, bridges and buildings: drawn once, since none of it changes. */
function drawLand(world: WorldData, extent: number): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = BASE;
  const c = canvas.getContext("2d")!;
  const at = (x: number, z: number) => toMap(x, z, extent, BASE);
  const scale = BASE / (2 * extent);

  const hf = new Heightfield(world);
  const range = Math.max(1e-3, world.max_height - world.min_height);
  for (let py = 0; py < BASE; py += BLOCK) {
    for (let px = 0; px < BASE; px += BLOCK) {
      const x = (px + BLOCK / 2) / scale - extent;
      const z = (py + BLOCK / 2) / scale - extent;
      const d = Math.hypot(x, z);
      if (d > extent) continue;
      if (d > world.radius) {
        c.fillStyle = "#2f5d2c";
      } else {
        // Higher ground is lighter.
        const t = (hf.heightAt(x, z) - world.min_height) / range;
        c.fillStyle = `hsl(100 45% ${32 + t * 26}%)`;
      }
      c.fillRect(px, py, BLOCK, BLOCK);
    }
  }

  c.lineCap = "round";
  c.lineJoin = "round";
  c.strokeStyle = "#4fa3e0";
  c.lineWidth = Math.max(3, world.water_half_width * 2 * scale);
  for (const creek of world.creeks) {
    c.beginPath();
    creek.forEach(([x, z], i) => {
      const p = at(x, z);
      if (i === 0) c.moveTo(p.x, p.y);
      else c.lineTo(p.x, p.y);
    });
    c.stroke();
  }

  c.strokeStyle = "#c9a36b";
  c.lineCap = "butt";
  for (const b of world.bridges) {
    const dx = Math.sin(b.rot) * (b.half_length + 2);
    const dz = Math.cos(b.rot) * (b.half_length + 2);
    const from = at(b.x - dx, b.z - dz);
    const to = at(b.x + dx, b.z + dz);
    c.lineWidth = Math.max(4, b.half_width * 2 * scale);
    c.beginPath();
    c.moveTo(from.x, from.y);
    c.lineTo(to.x, to.y);
    c.stroke();
  }

  for (const p of world.placements) {
    const name = world.models[p.model]?.name ?? "";
    if (p.collider <= 0 || inRoom(world.tavern, p.x, p.z)) continue;
    if (!name.startsWith("building_") && name !== "crypt") continue;
    const tavern = name.startsWith("building_tavern");
    const half = Math.max(tavern ? 5 : 3, p.collider * scale);
    const m = at(p.x, p.z);
    c.fillStyle = tavern ? "#ffd23f" : name === "crypt" ? "#8d8d99" : "#7a5230";
    c.strokeStyle = "#2a1c12";
    c.lineWidth = 1;
    c.fillRect(m.x - half, m.y - half, half * 2, half * 2);
    c.strokeRect(m.x - half, m.y - half, half * 2, half * 2);
  }
  return canvas;
}

/** A map of the whole world at the top right, with the player and whoever is near on it. */
export function createMinimap(root: HTMLElement, world: WorldData): Minimap {
  const extent = world.radius + FOREST_SHOWN;
  const land = drawLand(world, extent);
  const canvas = document.createElement("canvas");
  canvas.className = "minimap";
  root.append(canvas);
  const c = canvas.getContext("2d")!;
  let mode: MapMode = "small";
  let ratio = 1;
  const resize = () => {
    const size = SIZES[mode];
    ratio = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = canvas.height = Math.max(1, size * ratio);
    canvas.style.width = canvas.style.height = `${size}px`;
  };
  resize();

  return {
    draw: (x, z, dirX, dirZ, dots) => {
      const size = SIZES[mode];
      // Indoors it would cover the innkeeper's wares.
      canvas.hidden = size === 0 || inRoom(world.tavern, x, z) || cryptRoom(world.crypt, x, z) !== null;
      if (canvas.hidden) return;
      c.setTransform(ratio, 0, 0, ratio, 0, 0);
      c.clearRect(0, 0, size, size);
      c.drawImage(land, 0, 0, size, size);
      for (const dot of dots) {
        if (inRoom(world.tavern, dot.x, dot.z)) continue;
        const p = toMap(dot.x, dot.z, extent, size);
        c.fillStyle = dot.champion ? "#ff9f1a" : dot.monster ? "#e5484d" : dot.ally ? "#7ee081" : "#ffffff";
        c.beginPath();
        c.arc(p.x, p.y, dot.champion ? 5 : dot.monster ? 2 : dot.ally ? 3.5 : 3, 0, Math.PI * 2);
        c.fill();
        if (dot.champion) {
          c.strokeStyle = "#2a1c12";
          c.lineWidth = 1.5;
          c.stroke();
        }
      }
      const me = toMap(x, z, extent, size);
      c.translate(me.x, me.y);
      // The arrow is drawn pointing up, which is -Z.
      c.rotate(Math.atan2(dirX, -dirZ));
      c.fillStyle = "#ffe08a";
      c.strokeStyle = "#2a1c12";
      c.lineWidth = 1.5;
      c.beginPath();
      c.moveTo(0, -7);
      c.lineTo(5, 5);
      c.lineTo(0, 2);
      c.lineTo(-5, 5);
      c.closePath();
      c.fill();
      c.stroke();
    },
    cycle: () => {
      mode = nextMode(mode);
      resize();
    },
    dispose: () => canvas.remove(),
  };
}
