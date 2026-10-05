import { type SkillCue, skillCue } from "../../feel/cues";
import type { FxId } from "../../feel/fx";
import { type BurstEvent, type DamageEvent, HIT, type HealedEvent } from "../../feel/hits";
import { INTERRUPTING, MIN_FILL_SECONDS, releaseFlash, telegraphFill, telegraphStyle } from "../../feel/telegraph";
import type { Area } from "../../protocol/Area";
import type { SkillRef } from "../../protocol/SkillRef";
import type { EntityView } from "../entityView";
import type { FxOutput, Mark } from "./kit";
import { PathDust } from "./pathDust";

/** Seconds after a teleport goes off that its arrival plays, once the body is drawn there. */
export const END_DELAY = 0.15;

/** A fighter as this client draws it. */
export interface Actor {
  x: number;
  z: number;
  flags: number;
  view: EntityView;
}

/** The fighters on stage. */
export interface Stage {
  readonly me: number;
  actor(id: number): Actor | undefined;
  /** Every fighter on stage. */
  ids(): Iterable<number>;
  /**
   * Where `id` is on the path the server moved it along, as drawn: other fighters where they are
   * drawn, the player 100 ms behind on its own snapshots (it is drawn ahead, where it predicts
   * itself). Null for someone not drawn.
   */
  truth(id: number): { x: number; z: number } | null;
}

/** A move between its press and the end of its release flash. */
interface Pending {
  id: number;
  cue: SkillCue;
  started: number;
  windup: number;
  area: Area | null;
  facing: number;
  /** Where the maker stood at the press. */
  from: { x: number; z: number };
  mark: Mark | null;
  /** When it went off; null during the wind-up. */
  released: number | null;
}

/** An effect due where a fighter is drawn at a later moment. */
interface Later {
  id: number;
  at: number;
  fx: FxId;
}

/** Turns fight events into what they look like: telegraphs, casts, bursts and hit effects. */
export class CombatFx {
  private out: FxOutput;
  private stage: Stage;
  private pending: Pending[] = [];
  private later: Later[] = [];
  private dust = new PathDust();

  constructor(out: FxOutput, stage: Stage) {
    this.out = out;
    this.stage = stage;
  }

  /**
   * `id` started `skill` facing `facing` at `now` (seconds): the server's `Action`, or the
   * player's own predicted press. Its telegraph shows now, its cast when the wind-up ends.
   */
  action(id: number, skill: SkillRef, windup: number, area: Area | null, facing: number, now: number): void {
    this.cancel(id);
    const actor = this.stage.actor(id);
    if (!actor) return;
    const cue = skillCue(skill);
    const style = telegraphStyle(cue, area, id, this.stage.me);
    const mark = style && area ? this.out.mark(area, actor.x, actor.z, facing, style) : null;
    this.pending.push({ id, cue, started: now, windup, area, facing, from: { x: actor.x, z: actor.z }, mark, released: null });
  }

  /** Drops what `id`'s move still winding up was going to show: the server refused it. */
  cancel(id: number): void {
    this.pending = this.pending.filter((p) => {
      if (p.id !== id || p.released !== null) return true;
      p.mark?.remove();
      return false;
    });
  }

  burst(e: BurstEvent): void {
    const fx = skillCue(e.source).burst;
    if (fx) this.out.play(fx, { x: e.x, z: e.z, facing: 0, radius: e.radius });
  }

  hit(e: DamageEvent): void {
    const target = this.stage.actor(e.target);
    const at = target ?? { x: e.x, z: e.z };
    const from = e.attacker === null ? undefined : this.stage.actor(e.attacker);
    // Facing away from the attacker, so effects placed "behind" land between the two.
    const facing = from ? Math.atan2(at.x - from.x, at.z - from.z) : 0;
    const cue = skillCue(e.source);
    const blocked = (e.flags & HIT.blocked) !== 0;
    const fx = blocked ? "hit-block" : cue.hit;
    if (fx) this.out.play(fx, { x: at.x, z: at.z, facing });
    if (cue.tint && !blocked) target?.view.tint(cue.tint.color, cue.tint.seconds);
  }

  healed(e: HealedEvent): void {
    const at = this.stage.actor(e.target) ?? e;
    this.out.play("heal", { x: at.x, z: at.z, facing: 0 });
  }

  levelUp(id: number): void {
    const actor = this.stage.actor(id);
    if (actor) this.out.play("level-up", { x: actor.x, z: actor.z, facing: 0 });
  }

  /** A fighter came back to life at (x, z). */
  respawned(x: number, z: number): void {
    this.out.play("respawn", { x, z, facing: 0 });
  }

  /** `id` left: nothing of theirs plays any more. */
  forget(id: number): void {
    for (const p of this.pending) if (p.id === id) p.mark?.remove();
    this.pending = this.pending.filter((p) => p.id !== id);
    this.later = this.later.filter((l) => l.id !== id);
    this.dust.forget(id);
  }

  /** Moves telegraphs along, sets off moves whose wind-up is over and plays what has come due. */
  update(now: number, dt = 0): void {
    const keep: Pending[] = [];
    for (const p of this.pending) {
      if (p.released === null) {
        const actor = this.stage.actor(p.id);
        if (!actor || (actor.flags & INTERRUPTING) !== 0) {
          p.mark?.remove();
          continue;
        }
        p.mark?.place(actor.x, actor.z, p.facing);
        p.mark?.fill(telegraphFill(now - p.started, p.windup));
        if (now - p.started < p.windup) {
          keep.push(p);
          continue;
        }
        p.released = now;
        // A move with no wind-up may already have carried the player's own predicted body away.
        const at = p.windup < MIN_FILL_SECONDS ? p.from : actor;
        if (p.cue.cast) this.out.play(p.cue.cast, { x: at.x, z: at.z, facing: p.facing, area: p.area });
        if (p.cue.end) this.later.push({ id: p.id, at: now + END_DELAY, fx: p.cue.end });
      }
      const flash = releaseFlash(now - p.released);
      if (!p.mark || flash <= 0) {
        p.mark?.remove();
        continue;
      }
      p.mark.flash(flash);
      p.mark.setOpacity(flash);
      keep.push(p);
    }
    this.pending = keep;
    this.later = this.later.filter((l) => {
      if (now < l.at) return true;
      const actor = this.stage.actor(l.id);
      if (actor) this.out.play(l.fx, { x: actor.x, z: actor.z, facing: 0 });
      return false;
    });
    if (dt <= 0) return;
    for (const id of this.stage.ids()) {
      const at = this.stage.truth(id);
      if (!at) {
        this.dust.forget(id);
        continue;
      }
      for (const p of this.dust.step(id, at, dt)) this.out.play("dash-dust", { x: p.x, z: p.z, facing: 0 });
    }
  }
}
