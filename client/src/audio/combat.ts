import { type BurstEvent, type DamageEvent, HIT } from "../feel/hits";
import { GENERIC_IMPACT, type MoveSound, PROJECTILE_SOUNDS, STATUS_SOUNDS, moveSound, voiceSound } from "../feel/sounds";
import { statusChanges } from "../feel/statuses";
import { INTERRUPTING } from "../feel/telegraph";
import type { Event } from "../protocol/Event";
import type { MonsterKind } from "../protocol/MonsterKind";
import type { ProjectileKind } from "../protocol/ProjectileKind";
import type { SkillRef } from "../protocol/SkillRef";
import type { Stage } from "../render/fx/combat";
import type { SoundId } from "./ids";
import type { PlayOptions, Voice } from "./mixer";
import type { Sound } from "./sound";

/** Seconds a monster keeps quiet between barks at its basic attacks; a special always barks. */
export const BARK_COOLDOWN = 4;
/** A sound due more than this many seconds ago (the tab was hidden) is let go unheard rather than played in a pile with the rest. */
export const LATE_SECONDS = 0.3;

export type SoundOut = Pick<Sound, "play" | "stop">;

/** A move between its start and the end of its wind-up. */
interface Pending {
  id: number;
  sound: MoveSound;
  due: number;
  windup: Voice | null;
}

/** Turns fight events into sounds: wind-ups and releases, impacts, bursts, shots, barks, falls and risings. */
export class CombatSound {
  private out: SoundOut;
  private stage: Stage;
  private pending: Pending[] = [];
  /** Projectiles in flight: what they are, and whether they are the player's. */
  private shots = new Map<number, { kind: ProjectileKind; mine: boolean }>();
  /** When each monster last barked at an attack. */
  private barked = new Map<number, number>();
  /** Events are being shown long after they happened: keep the books, make no sound. */
  private quiet = false;

  constructor(out: SoundOut, stage: Stage) {
    this.out = out;
    this.stage = stage;
  }

  /** While `quiet`, events update what is in flight and in hand but play nothing: they happened long ago (the tab was hidden). */
  hush(quiet: boolean): void {
    this.quiet = quiet;
  }

  private play(id: SoundId, where: PlayOptions): Voice | null {
    return this.quiet ? null : this.out.play(id, where);
  }

  /** Where `id` is drawn, as play options; null for someone not on stage. */
  private at(id: number): PlayOptions | null {
    const actor = this.stage.actor(id);
    return actor ? { at: { x: actor.x, z: actor.z }, mine: id === this.stage.me } : null;
  }

  /**
   * `id` started `skill` at `now` (seconds): the server's `Action`, or the player's own predicted
   * press. Its wind-up sounds now and its release when the wind-up ends.
   */
  action(id: number, skill: SkillRef, windup: number, now: number): void {
    this.cancel(id);
    const where = this.at(id);
    if (!where) return;
    const sound = moveSound(skill);
    const voice = sound.windup ? this.play(sound.windup, where) : null;
    if (skill.type === "Monster") this.bark(id, skill.kind, skill.special, now, where);
    // A move shown long after it started has gone off already: no release to come.
    if (!this.quiet) this.pending.push({ id, sound, due: now + windup, windup: voice });
  }

  /** Drops what `id`'s move still winding up was going to sound: the server refused it. */
  cancel(id: number): void {
    this.pending = this.pending.filter((p) => {
      if (p.id !== id) return true;
      if (p.windup) this.out.stop(p.windup);
      return false;
    });
  }

  private bark(id: number, kind: MonsterKind, special: boolean, now: number, where: PlayOptions): void {
    const last = this.barked.get(id);
    if (!special && last !== undefined && now - last < BARK_COOLDOWN) return;
    this.barked.set(id, now);
    this.play(voiceSound(kind, "attack"), where);
  }

  hit(e: DamageEvent): void {
    const target = this.stage.actor(e.target);
    const where: PlayOptions = {
      at: target ? { x: target.x, z: target.z } : { x: e.x, z: e.z },
      mine: e.target === this.stage.me || e.attacker === this.stage.me,
    };
    if ((e.flags & HIT.blocked) !== 0) {
      this.play("hit.blocked", where);
      return;
    }
    this.play(moveSound(e.source).impact ?? GENERIC_IMPACT, where);
    if ((e.flags & HIT.heavy) !== 0) this.play("hit.heavy", where);
  }

  burst(e: BurstEvent): void {
    const sound = moveSound(e.source).burst;
    if (sound) this.play(sound, { at: { x: e.x, z: e.z }, mine: e.owner === this.stage.me });
  }

  /** Shots leaving and ending, and traps and turrets set down; other events are not its business. */
  projectile(e: Event): void {
    if (e.type === "Shot") {
      const mine = e.owner === this.stage.me;
      this.shots.set(e.id, { kind: e.kind, mine });
      const launch = PROJECTILE_SOUNDS[e.kind].launch;
      if (launch) this.play(launch, { at: { x: e.x, z: e.z }, mine });
    } else if (e.type === "ShotEnded") {
      const shot = this.shots.get(e.id);
      this.shots.delete(e.id);
      if (!shot) return;
      const cue = PROJECTILE_SOUNDS[shot.kind];
      const sound = e.burst > 0 ? cue.burst : cue.land;
      if (sound) this.play(sound, { at: { x: e.x, z: e.z }, mine: shot.mine });
    } else if (e.type === "Deployed") {
      this.play(e.kind === "Turret" ? "deploy.turret" : "deploy.trap", { at: { x: e.x, z: e.z } });
    }
  }

  /** A monster picked someone to fight. */
  aggro(id: number, kind: MonsterKind): void {
    const where = this.at(id);
    if (where) this.play(voiceSound(kind, "aggro"), where);
  }

  /** `id` fell: a monster's death cry, or a player's body hitting the ground. */
  died(id: number, kind: MonsterKind | null): void {
    const where = this.at(id);
    if (where) this.play(kind ? voiceSound(kind, "death") : "fall", where);
  }

  /** Someone came back to life at (x, z). */
  respawned(x: number, z: number, mine: boolean): void {
    this.play("respawn", { at: { x, z }, mine });
  }

  levelUp(id: number): void {
    const where = this.at(id);
    if (where) this.play("levelup", where);
  }

  /** The sounds of the statuses `id` just came under, from its snapshot flags. */
  statuses(id: number, before: number, after: number): void {
    const where = this.at(id);
    if (!where) return;
    for (const name of statusChanges(before, after).on) {
      const sound = STATUS_SOUNDS[name];
      if (sound) this.play(sound, where);
    }
  }

  /** `id` left: nothing of theirs sounds any more. */
  forget(id: number): void {
    this.cancel(id);
    this.barked.delete(id);
  }

  /**
   * Releases the moves whose wind-up is over; a maker stunned, staggered or dead before then makes
   * no sound, nor does a release long overdue.
   */
  update(now: number): void {
    this.pending = this.pending.filter((p) => {
      const actor = this.stage.actor(p.id);
      if (!actor || (actor.flags & INTERRUPTING) !== 0) {
        if (p.windup) this.out.stop(p.windup);
        return false;
      }
      if (now < p.due) return true;
      if (now - p.due > LATE_SECONDS) {
        if (p.windup) this.out.stop(p.windup);
        return false;
      }
      if (p.sound.release) this.play(p.sound.release, { at: { x: actor.x, z: actor.z }, mine: p.id === this.stage.me });
      return false;
    });
  }
}
