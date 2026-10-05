import { describe, expect, it } from "vitest";
import { FX_IDS } from "../../feel/fx";
import { RECIPES } from "./recipes";

describe("recipes", () => {
  it("makes every named effect out of something", () => {
    for (const id of FX_IDS) expect(RECIPES[id]?.length, id).toBeGreaterThan(0);
  });

  it("keeps every recipe within its budget, so a brawl cannot flood the pools", () => {
    for (const id of FX_IDS) {
      const pieces = RECIPES[id];
      const particles = pieces.reduce((n, p) => n + (p.type === "particles" ? p.count : 0), 0);
      const sprites = pieces.reduce((n, p) => n + (p.type === "sprite" ? p.count : 0), 0);
      expect(particles, id).toBeLessThanOrEqual(80);
      expect(sprites, id).toBeLessThanOrEqual(12);
      for (const p of pieces) {
        if (p.type === "particles") {
          expect(p.life[0], id).toBeGreaterThan(0);
          expect(p.life[0], id).toBeLessThanOrEqual(p.life[1]);
        }
      }
    }
  });
});
