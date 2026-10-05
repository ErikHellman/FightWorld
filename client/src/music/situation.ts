import type { MonsterKind } from "../protocol/MonsterKind";
import type { Intensity } from "./song";

/** A living monster this close is danger... */
export const DANGER_NEAR = 6;
/** ...and one this close coming at least APPROACH metres nearer over the last second. */
export const DANGER_FAR = 15;
export const APPROACH = 1;
/** A hit this close (or on or by the player) is a fight, for FIGHT_SECONDS after the last one. */
export const FIGHT_RANGE = 25;
export const FIGHT_SECONDS = 8;
/** A living boss this close brings its song; it stays until the boss is further than BOSS_FAR. */
export const BOSS_NEAR = 40;
export const BOSS_FAR = 55;
export const BOSSES: ReadonlySet<MonsterKind> = new Set<MonsterKind>(["SkeletonGolem", "BlackKnight"]);
/** Monsters further than this are not watched for coming closer. */
const WATCH = DANGER_FAR + 10;
/** Seconds between the distances kept for each watched monster. */
const SAMPLE = 0.1;

/** Someone on stage, as the music sees them. */
export interface Body {
  id: number;
  monster: MonsterKind | null;
  x: number;
  z: number;
  dead: boolean;
  inTavern: boolean;
}

export interface Seen {
  /** Seconds. */
  now: number;
  me: { id: number; x: number; z: number; dead: boolean };
  bodies: readonly Body[];
  /** The player is in the tavern. */
  tavern: boolean;
}

export interface Mood {
  intensity: Intensity;
  boss: boolean;
  dead: boolean;
  /** The boss just fell: once. */
  victory: boolean;
}

/** The tavern's intensity: alone 1, two to four players 2, five or more 3. */
export function crowdLevel(players: number): Intensity {
  return players >= 5 ? 3 : players >= 2 ? 2 : 1;
}

/** Danger, fights, a boss, the crowd and death, read each frame from who is where and the hits. */
export class Situation {
  private lastHit = Number.NEGATIVE_INFINITY;
  /** Recent distances of each watched monster, oldest first. */
  private distances = new Map<number, { t: number; d: number }[]>();
  private boss: number | null = null;

  /** A `Damage` event at `now`: it counts when it involves the player or lands within FIGHT_RANGE of them. */
  hit(e: { attacker: number | null; target: number; x: number; z: number }, me: { id: number; x: number; z: number }, now: number): void {
    if (e.attacker === me.id || e.target === me.id || Math.hypot(e.x - me.x, e.z - me.z) <= FIGHT_RANGE) this.lastHit = now;
  }

  update(seen: Seen): Mood {
    const { now, me } = seen;
    let danger = false;
    let players = 0;
    const watched = new Set<number>();
    for (const b of seen.bodies) {
      if (b.monster === null) {
        if (b.inTavern && !b.dead) players += 1;
        continue;
      }
      if (b.dead) continue;
      const d = Math.hypot(b.x - me.x, b.z - me.z);
      if (d > WATCH) continue;
      watched.add(b.id);
      const past = this.distances.get(b.id) ?? [];
      if (d <= DANGER_NEAR) danger = true;
      else if (d <= DANGER_FAR) {
        // The newest distance at least a second old.
        let then: { t: number; d: number } | undefined;
        for (const sample of past) if (sample.t <= now - 1) then = sample;
        if (then && then.d - d >= APPROACH) danger = true;
      }
      if (past.length === 0 || now - past[past.length - 1]!.t >= SAMPLE) past.push({ t: now, d });
      while (past.length > 1 && past[1]!.t <= now - 1) past.shift();
      this.distances.set(b.id, past);
    }
    for (const id of this.distances.keys()) if (!watched.has(id)) this.distances.delete(id);

    let victory = false;
    if (this.boss !== null) {
      const boss = seen.bodies.find((b) => b.id === this.boss);
      if (!boss) this.boss = null;
      else if (boss.dead) {
        victory = true;
        this.boss = null;
      } else if (Math.hypot(boss.x - me.x, boss.z - me.z) > BOSS_FAR) this.boss = null;
    }
    if (this.boss === null && !victory) {
      let nearest = BOSS_NEAR;
      for (const b of seen.bodies) {
        if (!b.monster || !BOSSES.has(b.monster) || b.dead) continue;
        const d = Math.hypot(b.x - me.x, b.z - me.z);
        if (d <= nearest) {
          nearest = d;
          this.boss = b.id;
        }
      }
    }

    // The fight that killed the player, or goes on over the body, is over once they rise.
    if (me.dead) this.lastHit = Number.NEGATIVE_INFINITY;
    const fighting = now - this.lastHit < FIGHT_SECONDS;
    const intensity: Intensity = seen.tavern ? crowdLevel(players) : fighting ? 3 : danger ? 2 : 1;
    return { intensity, boss: this.boss !== null, dead: me.dead, victory };
  }
}
