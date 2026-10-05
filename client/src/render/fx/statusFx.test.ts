import * as THREE from "three";
import { describe, expect, it } from "vitest";
import type { FxId } from "../../feel/fx";
import { FLAG } from "../../ui/status";
import type { EntityView } from "../entityView";
import type { Glow } from "../reactions";
import { StatusFx } from "./statusFx";

class FakeView {
  object = new THREE.Group();
  height = 2;
  glowed: Glow | null = null;
  wobbling = false;
  opacity = 1;

  glow(glow: Glow | null): void {
    this.glowed = glow;
  }

  wobble(on: boolean): void {
    this.wobbling = on;
  }

  setOpacity(opacity: number): void {
    this.opacity = opacity;
  }
}

const as = (view: FakeView) => view as unknown as EntityView;

function setup() {
  const played: FxId[] = [];
  const statuses = new StatusFx({ play: (id) => played.push(id) });
  return { played, statuses };
}

describe("StatusFx", () => {
  it("dresses a body for its statuses and undresses it when they end or it dies", () => {
    const { statuses } = setup();
    const view = new FakeView();
    statuses.update(5, as(view), FLAG.rooted | FLAG.blocking, 0.016, 0);
    expect(view.object.children).toHaveLength(2);
    statuses.update(5, as(view), FLAG.blocking, 0.016, 0.016);
    expect(view.object.children).toHaveLength(1);
    statuses.update(5, as(view), FLAG.dead | FLAG.blocking, 0.016, 0.032);
    expect(view.object.children).toHaveLength(0);
  });

  it("keeps what a body wears when its view is rebuilt", () => {
    const { statuses } = setup();
    const old = new FakeView();
    const rebuilt = new FakeView();
    statuses.update(5, as(old), FLAG.rooted, 0.016, 0);
    statuses.update(5, as(rebuilt), FLAG.rooted, 0.016, 0.016);
    expect(old.object.children).toHaveLength(0);
    expect(rebuilt.object.children).toHaveLength(1);
  });

  it("takes everything off a body that leaves", () => {
    const { statuses } = setup();
    const view = new FakeView();
    statuses.update(5, as(view), FLAG.rooted, 0.016, 0);
    statuses.remove(5);
    expect(view.object.children).toHaveLength(0);
  });

  it("glows and fades for its statuses, and stops when they end", () => {
    const { statuses } = setup();
    const view = new FakeView();
    statuses.update(5, as(view), FLAG.slowed | FLAG.stealth, 0.016, 0);
    expect(view.glowed).toEqual({ color: 0x7fc8ff, level: 0.35 });
    expect(view.opacity).toBe(0.4);
    expect(view.wobbling).toBe(false);
    statuses.update(5, as(view), 0, 0.016, 0.016);
    expect(view.glowed).toBeNull();
    expect(view.opacity).toBe(1);
  });

  it("gives off particles at the status's rate", () => {
    const { statuses, played } = setup();
    const view = new FakeView();
    for (let i = 0; i < 8; i++) statuses.update(5, as(view), FLAG.regen, 0.125, i * 0.125);
    expect(played).toEqual(Array(8).fill("mote"));
  });

  it("gives off nothing for a body this client cannot see", () => {
    const { statuses, played } = setup();
    const view = new FakeView();
    view.object.visible = false;
    for (let i = 0; i < 8; i++) statuses.update(5, as(view), FLAG.regen, 0.125, i * 0.125);
    expect(played).toEqual([]);
  });

  it("does not make up for a long pause all at once", () => {
    const { statuses, played } = setup();
    const view = new FakeView();
    statuses.update(5, as(view), FLAG.regen, 600, 0);
    expect(played.length).toBeLessThanOrEqual(3);
  });
});
