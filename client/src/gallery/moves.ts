import { HIT } from "../feel/hits";
import type { Anim } from "../protocol/Anim";
import type { Area } from "../protocol/Area";
import type { ClassId } from "../protocol/ClassId";
import type { DeployableKind } from "../protocol/DeployableKind";
import type { Event } from "../protocol/Event";
import type { MonsterKind } from "../protocol/MonsterKind";
import type { ProjectileKind } from "../protocol/ProjectileKind";
import type { SkillInfo } from "../protocol/SkillInfo";
import type { SkillRef } from "../protocol/SkillRef";

/** What the gallery needs to fake a move the way the server reports it. Looks only; not the rules. */
export interface MoveSpec {
  skill: SkillRef;
  name: string;
  anim: Anim;
  windup: number;
  lock: number;
  area: Area | null;
  heavy: boolean;
  dash: { distance: number; duration: number } | null;
  teleport: number;
  shots: { kind: ProjectileKind; count: number; spread: number; speed: number; range: number; burst: number } | null;
  /** Radius of the area burst it sets off when it goes off (after any dash); 0 for none. */
  nova: number;
  deploy: DeployableKind | null;
  /** Heals its maker over the next seconds. */
  heals: boolean;
}

/** An event and when, in seconds after the press, the server would send it. */
export interface Step {
  at: number;
  event: Event;
}

// Copied from crates/game/src/combat/defs.rs: what the kit the client gets does not say.
const EXPLODES: Partial<Record<ProjectileKind, number>> = { Bomb: 3.5, Fireball: 3.0, Roots: 2.5 };
const LANDING_NOVA: Record<string, number> = { "Barbarian:1": 3.0 };
const DEPLOYS: Record<string, DeployableKind> = { "Engineer:1": "Turret", "Ranger:3": "Trap" };
const HEALS = new Set(["Engineer:3", "Druid:3"]);
const MUZZLE = 0.8;
const TRAP_RADIUS = 1.6;
const TURRET_SHOT = { speed: 24, range: 16 };

export function classMove(cls: ClassId, slot: number, info: SkillInfo): MoveSpec {
  const key = `${cls}:${slot}`;
  const m = info.motion;
  const v = info.volley;
  return {
    skill: { type: "Class", class: cls, slot },
    name: info.name,
    anim: info.anim,
    windup: info.windup,
    lock: info.lock,
    area: info.area,
    heavy: info.heavy,
    dash: m?.type === "Dash" ? { distance: m.distance, duration: m.duration } : null,
    teleport: m?.type === "Teleport" ? m.distance : 0,
    shots: v ? { kind: v.kind, count: v.count, spread: v.spread, speed: v.speed, range: v.range, burst: EXPLODES[v.kind] ?? 0 } : null,
    nova: info.area?.type === "Circle" ? info.area.radius : (LANDING_NOVA[key] ?? 0),
    deploy: DEPLOYS[key] ?? null,
    heals: HEALS.has(key),
  };
}

const arc = (range: number, half_angle: number): Area => ({ type: "Arc", range, half_angle });
const circle = (radius: number): Area => ({ type: "Circle", radius });

function monster(
  kind: MonsterKind,
  special: boolean,
  name: string,
  anim: Anim,
  windup: number,
  lock: number,
  area: Area | null,
  heavy: boolean,
  extra: Partial<MoveSpec> = {},
): MoveSpec {
  return {
    skill: { type: "Monster", kind, special },
    name,
    anim,
    windup,
    lock,
    area,
    heavy,
    dash: null,
    teleport: 0,
    shots: null,
    nova: area?.type === "Circle" ? area.radius : 0,
    deploy: null,
    heals: false,
    ...extra,
  };
}

const bolts = (count: number, spread: number, speed: number) => ({ kind: "Bolt" as const, count, spread, speed, range: 18, burst: 0 });

// Copied from crates/game/src/monsters/defs.rs.
export const MONSTER_MOVES: Record<MonsterKind, { attack: MoveSpec; special: MoveSpec | null }> = {
  SkeletonMinion: { attack: monster("SkeletonMinion", false, "Slash", "Slash", 0.4, 0.8, arc(2.4, 0.9), false), special: null },
  SkeletonRogue: { attack: monster("SkeletonRogue", false, "Stab", "Stab", 0.25, 0.5, arc(2.2, 0.7), false), special: null },
  SkeletonWarrior: {
    attack: monster("SkeletonWarrior", false, "Chop", "Chop", 0.5, 0.9, arc(2.8, 1.0), false),
    special: monster("SkeletonWarrior", true, "Shield Bash", "Stab", 0.35, 0.7, arc(2.6, 0.8), true),
  },
  SkeletonMage: {
    attack: monster("SkeletonMage", false, "Bolt", "Cast", 0.6, 0.9, null, false, { shots: bolts(1, 0, 14) }),
    special: null,
  },
  Necromancer: {
    attack: monster("Necromancer", false, "Dark Bolts", "Cast", 0.5, 0.8, null, false, { shots: bolts(3, 0.25, 15) }),
    special: monster("Necromancer", true, "Chill", "CastLong", 0.5, 0.9, circle(4.5), true),
  },
  SkeletonGolem: {
    attack: monster("SkeletonGolem", false, "Smash", "Chop", 0.52, 1.2, arc(3.8, 1.0), true),
    special: monster("SkeletonGolem", true, "Slam", "Spin", 0.8, 1.4, circle(5), true),
  },
  OrcRaider: { attack: monster("OrcRaider", false, "Chop", "Chop", 0.4, 0.75, arc(2.6, 0.9), false), special: null },
  OrcBrute: {
    attack: monster("OrcBrute", false, "Cleave", "Chop", 0.65, 1.1, arc(3.4, 1.0), true),
    special: monster("OrcBrute", true, "Stomp", "Spin", 0.5, 1.0, arc(3.2, 1.2), true),
  },
  PlantWarrior: {
    attack: monster("PlantWarrior", false, "Spear", "Stab", 0.4, 0.8, arc(3.0, 0.5), false),
    special: monster("PlantWarrior", true, "Thorn Shot", "Throw", 0.45, 0.8, null, true, {
      shots: { kind: "Thorn", count: 1, spread: 0, speed: 18, range: 16, burst: 0 },
    }),
  },
  Werewolf: {
    attack: monster("Werewolf", false, "Claw", "Slash", 0.25, 0.55, arc(2.4, 1.0), false),
    special: monster("Werewolf", true, "Pounce", "Chop", 0.1, 0.5, { type: "Line", length: 6, width: 1.5 }, true, {
      dash: { distance: 6, duration: 0.3 },
    }),
  },
  BlackKnight: {
    attack: monster("BlackKnight", false, "Dark Slash", "Slash", 0.5, 0.9, arc(3.6, 1.0), true),
    special: monster("BlackKnight", true, "Whirlwind", "Spin", 0.4, 1.0, circle(4.5), true),
  },
};

/** Where the maker of `move` ends up going along `dir`: a dash straight at the target stops at arm's length. */
export function landing(move: MoveSpec, gap: number, dir = { x: 0, z: 1 }): { x: number; z: number } {
  const reach = move.dash?.distance ?? 0;
  const length = dir.z > 0.99 ? Math.min(reach, gap - 1.2) : reach;
  return { x: dir.x * length, z: dir.z * length };
}

/**
 * The events the server would send for `move`, made by `caster` standing at the origin and
 * facing `dir`, with `target` standing `gap` metres along +Z.
 */
export function moveEvents(
  move: MoveSpec,
  caster: number,
  target: number,
  gap: number,
  ids: { next(): number },
  dir = { x: 0, z: 1 },
): Step[] {
  const steps: Step[] = [];
  const at = (t: number, event: Event) => steps.push({ at: t, event });
  const hit = (t: number) =>
    at(t, {
      type: "Damage",
      target,
      attacker: caster,
      source: move.skill,
      flags: move.heavy ? HIT.heavy | HIT.knockback : 0,
      amount: 12,
      x: 0,
      z: gap,
    });
  at(0, { type: "Action", id: caster, anim: move.anim, skill: move.skill, windup: move.windup, lock: move.lock, area: move.area, dir_x: dir.x, dir_z: dir.z });
  const go = move.windup + (move.dash?.duration ?? 0);
  const end = landing(move, gap, dir);
  if (move.shots) {
    const { kind, count, spread, speed, range, burst } = move.shots;
    for (let i = 0; i < count; i++) {
      const offset = count > 1 ? -spread + (2 * spread * i) / (count - 1) : 0;
      const dx = Math.sin(offset);
      const dz = Math.cos(offset);
      const id = ids.next();
      at(move.windup, { type: "Shot", id, owner: caster, kind, x: dx * MUZZLE, z: dz * MUZZLE, dir_x: dx, dir_z: dz, speed, range });
      if (Math.abs(offset) < 1e-6) {
        const t = move.windup + (gap - MUZZLE) / speed;
        at(t, { type: "ShotEnded", id, x: 0, z: gap, burst });
        hit(t);
      } else {
        at(move.windup + range / speed, { type: "ShotEnded", id, x: dx * (MUZZLE + range), z: dz * (MUZZLE + range), burst: 0 });
      }
    }
  } else if (move.nova > 0) {
    at(go, { type: "Burst", owner: caster, source: move.skill, x: end.x, z: end.z, radius: move.nova });
    if (Math.hypot(end.x, gap - end.z) <= move.nova + 0.5) hit(go);
  } else if (move.area?.type === "Arc" || (move.area?.type === "Line" && move.heavy)) {
    hit(go);
  }
  if (move.deploy) {
    const id = ids.next();
    const [x, z] = [0, 1.5];
    at(move.windup, { type: "Deployed", id, kind: move.deploy, x, z });
    if (move.deploy === "Trap") {
      at(move.windup + 1, { type: "Burst", owner: caster, source: move.skill, x, z, radius: TRAP_RADIUS });
      at(move.windup + 1, { type: "Undeployed", id });
    } else {
      for (const k of [1, 2, 3]) {
        const shot = ids.next();
        const t = move.windup + k;
        const lands = t + (gap - z) / TURRET_SHOT.speed;
        at(t, { type: "Shot", id: shot, owner: caster, kind: "TurretShot", x, z, dir_x: 0, dir_z: 1, ...TURRET_SHOT });
        at(lands, { type: "ShotEnded", id: shot, x: 0, z: gap, burst: 0 });
        hit(lands);
      }
      at(move.windup + 4, { type: "Undeployed", id });
    }
  }
  if (move.heals) for (const k of [1, 2]) at(move.windup + k, { type: "Healed", target: caster, amount: 10, x: 0, z: 0 });
  return steps.sort((a, b) => a.at - b.at);
}
