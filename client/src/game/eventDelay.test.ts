import { describe, expect, it } from "vitest";
import type { Event } from "../protocol/Event";
import { EventDelay, playsNow } from "./eventDelay";

const ME = 7;

const action = (id: number): Event => ({
  type: "Action",
  id,
  anim: "Slash",
  skill: { type: "Class", class: "Knight", slot: 0 },
  windup: 0.25,
  lock: 0.45,
  area: null,
  dir_x: 0,
  dir_z: 1,
});
const damage = (target: number, attacker: number | null): Event => ({
  type: "Damage",
  target,
  attacker,
  source: null,
  flags: 0,
  amount: 5,
  x: 0,
  z: 0,
});
const shot = (id: number, owner: number): Event => ({
  type: "Shot",
  id,
  owner,
  kind: "Arrow",
  x: 0,
  z: 0,
  dir_x: 0,
  dir_z: 1,
  speed: 30,
  range: 28,
});

describe("which events wait for the interpolated bodies", () => {
  it("plays what is about the player at once and holds the rest", () => {
    const mine = new Set([40]);
    expect(playsNow(action(ME), ME, mine)).toBe(true);
    expect(playsNow(action(3), ME, mine)).toBe(false);
    expect(playsNow(damage(ME, 3), ME, mine), "hit by someone").toBe(true);
    expect(playsNow(damage(3, ME), ME, mine), "our own hit").toBe(true);
    expect(playsNow(damage(3, 4), ME, mine)).toBe(false);
    expect(playsNow(damage(3, null), ME, mine)).toBe(false);
    expect(playsNow({ type: "Healed", target: ME, amount: 4, x: 0, z: 0 }, ME, mine)).toBe(true);
    expect(playsNow({ type: "Healed", target: 3, amount: 4, x: 0, z: 0 }, ME, mine)).toBe(false);
    expect(playsNow(shot(41, ME), ME, mine)).toBe(true);
    expect(playsNow(shot(41, 3), ME, mine)).toBe(false);
    expect(playsNow({ type: "ShotEnded", id: 40, x: 0, z: 0, burst: 0 }, ME, mine)).toBe(true);
    expect(playsNow({ type: "ShotEnded", id: 41, x: 0, z: 0, burst: 0 }, ME, mine)).toBe(false);
    expect(playsNow({ type: "Burst", owner: ME, source: { type: "Class", class: "Knight", slot: 2 }, x: 0, z: 0, radius: 3 }, ME, mine)).toBe(true);
    expect(playsNow({ type: "Burst", owner: 3, source: { type: "Class", class: "Knight", slot: 2 }, x: 0, z: 0, radius: 3 }, ME, mine)).toBe(false);
    expect(playsNow({ type: "Died", id: 3, killer: null }, ME, mine), "deaths are not delayed").toBe(true);
    expect(playsNow({ type: "DropGone", id: 9 }, ME, mine)).toBe(true);
  });
});

describe("EventDelay", () => {
  it("holds events for the delay, then hands them over oldest first", () => {
    const delay = new EventDelay(100);
    delay.push(action(1), 1000);
    delay.push(action(2), 1030);
    expect(delay.take(1099)).toEqual([]);
    expect(delay.take(1100)).toEqual([action(1)]);
    delay.push(action(3), 1110);
    expect(delay.take(1500)).toEqual([action(2), action(3)]);
    expect(delay.take(2000)).toEqual([]);
  });

  it("tells how long overdue the oldest event waiting is, as after a hidden tab", () => {
    const delay = new EventDelay(100);
    expect(delay.lateness(1000)).toBe(0);
    delay.push(action(1), 1000);
    delay.push(action(2), 1030);
    expect(delay.lateness(1050)).toBe(0);
    expect(delay.lateness(1120)).toBe(20);
    expect(delay.lateness(5100)).toBe(4000);
    delay.take(5100);
    expect(delay.lateness(5100)).toBe(0);
  });
});
