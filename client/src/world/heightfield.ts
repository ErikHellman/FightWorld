import type { WorldData } from "../protocol/WorldData";

export type HeightData = Pick<WorldData, "grid_size" | "cell" | "origin" | "min_height" | "max_height" | "heights">;

function clamp(v: number, lo: number, hi: number): number {
  // NaN compares false both ways; treat it as the low edge.
  return v > hi ? hi : v > lo ? v : lo;
}

/** The terrain heights sent by the server, sampled the same way the server samples them. */
export class Heightfield {
  readonly size: number;
  readonly cell: number;
  readonly origin: number;
  private heights: Float32Array;

  constructor(world: HeightData) {
    this.size = world.grid_size;
    this.cell = world.cell;
    this.origin = world.origin;
    const bytes = world.heights;
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const range = world.max_height - world.min_height;
    this.heights = new Float32Array(this.size * this.size);
    for (let i = 0; i < this.heights.length; i++) {
      this.heights[i] = world.min_height + (view.getUint16(i * 2, true) / 65535) * range;
    }
  }

  at(ix: number, iz: number): number {
    return this.heights[iz * this.size + ix];
  }

  /** Bilinear height; positions outside the grid use the nearest edge. */
  heightAt(x: number, z: number): number {
    const last = this.size - 1;
    const fx = clamp((x - this.origin) / this.cell, 0, last);
    const fz = clamp((z - this.origin) / this.cell, 0, last);
    const ix = Math.min(Math.floor(fx), last - 1);
    const iz = Math.min(Math.floor(fz), last - 1);
    const tx = fx - ix;
    const tz = fz - iz;
    const top = this.at(ix, iz) + (this.at(ix + 1, iz) - this.at(ix, iz)) * tx;
    const bottom = this.at(ix, iz + 1) + (this.at(ix + 1, iz + 1) - this.at(ix, iz + 1)) * tx;
    return top + (bottom - top) * tz;
  }
}
