import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { DUST_PARTICLES, GLOW_PARTICLES, type Particle, ParticleField, particleAt } from "./particles";

const particle = (over: Partial<Particle> = {}): Particle => ({
  x: 0, y: 1, z: 0, vx: 1, vy: 2, vz: 0, gravity: 10, life: 1, size0: 0.2, size1: 0.1, color: 0xffffff, alpha: 1, ...over,
});

describe("particleAt", () => {
  it("moves along its velocity and falls", () => {
    expect(particleAt(particle(), 0.5)).toEqual({ x: 0.5, y: 0.75, z: 0 });
  });
});

describe("ParticleField", () => {
  it("never holds more than its capacity, reusing the oldest slots", () => {
    const field = new ParticleField(100, THREE.AdditiveBlending);
    for (let i = 0; i < 250; i++) field.spawn(particle(), 0);
    expect(field.alive(0.1)).toBe(100);
  });

  it("lets a particle go when its life is over", () => {
    const field = new ParticleField(10, THREE.NormalBlending);
    field.spawn(particle({ life: 0.5 }), 2);
    expect(field.alive(2.4)).toBe(1);
    expect(field.alive(2.6)).toBe(0);
  });

  it("caps glow and dust at 2,000 particles together", () => {
    expect(GLOW_PARTICLES + DUST_PARTICLES).toBe(2000);
  });
});
