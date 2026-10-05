import { describe, expect, it } from "vitest";
import { type DamageEvent, HIT } from "../feel/hits";
import type { Event } from "../protocol/Event";
import type { ProjectileKind } from "../protocol/ProjectileKind";
import type { SkillRef } from "../protocol/SkillRef";
import type { EntityView } from "../render/entityView";
import type { Actor, Stage } from "../render/fx/combat";
import { FLAG } from "../ui/status";
import { BARK_COOLDOWN, CombatSound, LATE_SECONDS, type SoundOut } from "./combat";
import type { SoundId } from "./ids";
import type { PlayOptions, Voice } from "./mixer";

const ME = 1;
const FOE = 2;
const WOLF = 3;

function setup() {
  const body = (x: number, z: number): Actor => ({ x, z, flags: 0, view: {} as EntityView });
  const bodies = new Map<number, Actor>([
    [ME, body(0, 0)],
    [FOE, body(5, 0)],
    [WOLF, body(0, 8)],
  ]);
  const played: { id: SoundId; opts: PlayOptions }[] = [];
  const stopped: Voice[] = [];
  const out: SoundOut = {
    play: (id, opts = {}) => {
      played.push({ id, opts });
      return { id, mine: opts.mine ?? false, level: 1 };
    },
    stop: (voice) => {
      stopped.push(voice);
    },
  };
  const stage: Stage = { me: ME, actor: (id) => bodies.get(id), ids: () => bodies.keys(), truth: () => null };
  return { sound: new CombatSound(out, stage), bodies, played, stopped, ids: () => played.map((p) => p.id) };
}

const ranger = (slot: number): SkillRef => ({ type: "Class", class: "Ranger", slot });
const hit = (more: Partial<DamageEvent>): DamageEvent => ({
  type: "Damage",
  target: FOE,
  attacker: ME,
  source: { type: "Class", class: "Knight", slot: 0 },
  flags: 0,
  amount: 10,
  x: 5,
  z: 0,
  ...more,
});
const shot = (id: number, kind: ProjectileKind, owner = ME): Event => ({
  type: "Shot",
  id,
  owner,
  kind,
  x: 0,
  z: 0,
  dir_x: 0,
  dir_z: 1,
  speed: 20,
  range: 20,
});

describe("CombatSound", () => {
  it("draws a bow on the press and looses it where the archer stands when the wind-up ends", () => {
    const { sound, bodies, played, ids } = setup();
    sound.action(FOE, ranger(1), 0.6, 10);
    expect(ids()).toEqual(["bow.draw"]);
    bodies.get(FOE)!.x = 6;
    sound.update(10.3);
    expect(ids()).toEqual(["bow.draw"]);
    sound.update(10.6);
    sound.update(11);
    expect(ids()).toEqual(["bow.draw", "bow.shoot"]);
    expect(played[1]!.opts).toEqual({ at: { x: 6, z: 0 }, mine: false });
  });

  it("goes quiet when the maker is stunned, staggered or killed during the wind-up", () => {
    for (const flag of [FLAG.stunned, FLAG.staggered, FLAG.dead]) {
      const { sound, bodies, stopped, ids } = setup();
      sound.action(FOE, ranger(1), 0.6, 10);
      bodies.get(FOE)!.flags = flag;
      sound.update(10.6);
      expect(ids()).toEqual(["bow.draw"]);
      expect(stopped.map((voice) => voice.id)).toEqual(["bow.draw"]);
    }
  });

  it("drops a refused press: its wind-up stops and it never goes off", () => {
    const { sound, stopped, ids } = setup();
    sound.action(ME, ranger(1), 0.6, 10);
    sound.cancel(ME);
    sound.update(11);
    expect(ids()).toEqual(["bow.draw"]);
    expect(stopped).toHaveLength(1);
  });

  it("plays the player's own moves as the player's", () => {
    const { sound, played } = setup();
    sound.action(ME, ranger(0), 0.3, 0);
    sound.update(0.3);
    expect(played.map((p) => [p.id, p.opts.mine])).toEqual([["bow.shoot", true]]);
  });

  it("clangs for a blocked hit, thuds on top of a heavy one, and knows an unknown one by its thud", () => {
    const { sound, ids } = setup();
    sound.hit(hit({ flags: HIT.blocked }));
    sound.hit(hit({ flags: HIT.heavy }));
    sound.hit(hit({ source: null }));
    expect(ids()).toEqual(["hit.blocked", "hit.blade", "hit.heavy", "hit.blunt"]);
  });

  it("counts a hit as the player's when they dealt or took it", () => {
    const { sound, played } = setup();
    sound.hit(hit({ attacker: ME, target: FOE }));
    sound.hit(hit({ attacker: FOE, target: ME }));
    sound.hit(hit({ attacker: WOLF, target: FOE }));
    expect(played.map((p) => p.opts.mine)).toEqual([true, true, false]);
    expect(played[1]!.opts.at).toEqual({ x: 0, z: 0 });
  });

  it("barks at a monster's attacks at most every few seconds, and at every special", () => {
    const { sound, ids } = setup();
    const claw: SkillRef = { type: "Monster", kind: "Werewolf", special: false };
    const pounce: SkillRef = { type: "Monster", kind: "Werewolf", special: true };
    sound.action(WOLF, claw, 0.25, 0);
    sound.action(WOLF, claw, 0.25, 1);
    sound.action(WOLF, pounce, 0.2, 2);
    sound.action(WOLF, claw, 0.25, 2 + BARK_COOLDOWN);
    expect(ids().filter((id) => id.startsWith("voice."))).toEqual(["voice.wolf.attack", "voice.wolf.attack", "voice.wolf.attack"]);
  });

  it("sounds a burst by its move", () => {
    const { sound, ids } = setup();
    sound.burst({ type: "Burst", owner: FOE, source: { type: "Class", class: "Barbarian", slot: 1 }, x: 1, z: 1, radius: 3 });
    sound.burst({ type: "Burst", owner: FOE, source: { type: "Class", class: "Knight", slot: 2 }, x: 1, z: 1, radius: 3 });
    expect(ids()).toEqual(["slam"]);
  });

  it("lands or bursts a shot by its kind, and fires a turret's", () => {
    const { sound, played, ids } = setup();
    sound.projectile(shot(1, "Arrow"));
    sound.projectile(shot(2, "Bomb"));
    sound.projectile(shot(3, "TurretShot", FOE));
    sound.projectile({ type: "ShotEnded", id: 1, x: 0, z: 5, burst: 0 });
    sound.projectile({ type: "ShotEnded", id: 2, x: 0, z: 5, burst: 3.5 });
    sound.projectile({ type: "ShotEnded", id: 99, x: 0, z: 5, burst: 0 });
    expect(ids()).toEqual(["turret.shoot", "land.thunk", "explode"]);
    expect(played[1]!.opts).toEqual({ at: { x: 0, z: 5 }, mine: true });
  });

  it("clinks when a trap or a turret is set down", () => {
    const { sound, ids } = setup();
    sound.projectile({ type: "Deployed", id: 5, kind: "Trap", x: 0, z: 0 });
    sound.projectile({ type: "Deployed", id: 6, kind: "Turret", x: 0, z: 0 });
    expect(ids()).toEqual(["deploy.trap", "deploy.turret"]);
  });

  it("howls when a monster picks a fight, cries out when it dies, and thuds when a player falls", () => {
    const { sound, played, ids } = setup();
    sound.aggro(WOLF, "Werewolf");
    sound.died(WOLF, "Werewolf");
    sound.died(ME, null);
    expect(ids()).toEqual(["voice.wolf.aggro", "voice.wolf.death", "fall"]);
    expect(played[2]!.opts.mine).toBe(true);
  });

  it("chimes for a rising and a level-up", () => {
    const { sound, ids } = setup();
    sound.respawned(3, 4, true);
    sound.levelUp(FOE);
    expect(ids()).toEqual(["respawn", "levelup"]);
  });

  it("rings once when a fighter is dazed, not again while it lasts", () => {
    const { sound, ids } = setup();
    sound.statuses(FOE, 0, FLAG.stunned);
    sound.statuses(FOE, FLAG.stunned, FLAG.stunned);
    sound.statuses(FOE, FLAG.stunned, FLAG.stunned | FLAG.rooted);
    expect(ids()).toEqual(["daze", "roots"]);
  });

  it("lets a release go unheard when it comes due long after its time, as after a hidden tab", () => {
    const { sound, stopped, ids } = setup();
    sound.action(FOE, ranger(1), 0.6, 10);
    sound.update(10 + 0.6 + LATE_SECONDS + 0.5);
    expect(ids()).toEqual(["bow.draw"]);
    expect(stopped).toHaveLength(1);
    // A little late, as a slow frame makes it, still sounds.
    sound.action(FOE, ranger(0), 0.3, 20);
    sound.update(20.35);
    expect(ids()).toEqual(["bow.draw", "bow.shoot"]);
  });

  it("keeps its books but makes no sound while hushed, for events shown long after they happened", () => {
    const { sound, ids } = setup();
    sound.hush(true);
    sound.projectile(shot(1, "Arrow"));
    sound.projectile(shot(2, "Arrow"));
    sound.projectile({ type: "ShotEnded", id: 1, x: 0, z: 5, burst: 0 });
    sound.action(FOE, ranger(1), 0.6, 10);
    sound.hit(hit({}));
    sound.hush(false);
    sound.update(10.6);
    // The shot still in flight lands aloud; the one that ended while hushed is gone.
    sound.projectile({ type: "ShotEnded", id: 2, x: 0, z: 5, burst: 0 });
    sound.projectile({ type: "ShotEnded", id: 1, x: 0, z: 5, burst: 0 });
    expect(ids()).toEqual(["land.thunk"]);
  });

  it("forgets a fighter who leaves", () => {
    const { sound, stopped, ids } = setup();
    sound.action(FOE, ranger(1), 0.6, 0);
    sound.forget(FOE);
    sound.update(1);
    expect(ids()).toEqual(["bow.draw"]);
    expect(stopped).toHaveLength(1);
  });
});
