import type { DamageEvent } from "../feel/hits";
import type { EntityInfo } from "../protocol/EntityInfo";
import { FLAG } from "../ui/status";
import { inRoom } from "../world/tavern";
import { type AreaMap, AreaDwell, areaAt } from "./area";
import type { MusicState } from "./conductor";
import { type Body, Situation } from "./situation";
import type { StingerKind } from "./stinger";

/** Seconds after rising during which the area is taken at once: a respawn lands far from the corpse. */
export const RISE_SECONDS = 1;

/** What the director tells the music; the game's `Music` fits. */
export interface MusicOut {
  update(state: MusicState): void;
  stinger(kind: StingerKind): void;
}

/** Someone on stage; game.ts's entities fit. */
export interface Actor {
  info: EntityInfo;
  flags: number;
  x: number;
  z: number;
}

/** Turns what the game sees into what the music follows: the area, the situation and the boss's fall. */
export class MusicDirector {
  private music: MusicOut;
  private map: AreaMap;
  private dwell = new AreaDwell();
  private situation = new Situation();
  /** When the player was last seen dead. */
  private deadAt = Number.NEGATIVE_INFINITY;

  constructor(music: MusicOut, map: AreaMap) {
    this.music = music;
    this.map = map;
  }

  /** A hit somewhere; the player `myId` is at `at`; `now` in seconds. */
  hit(e: DamageEvent, myId: number, at: { x: number; z: number }, now: number): void {
    this.situation.hit(e, { id: myId, x: at.x, z: at.z }, now);
  }

  /** Every frame: `now` in seconds, the player `myId` drawn at `at`, everyone on stage, the sky's night and the eased rain. */
  update(now: number, myId: number, at: { x: number; z: number }, actors: ReadonlyMap<number, Actor>, night: number, rain: number): void {
    const me = actors.get(myId);
    const dead = me ? (me.flags & FLAG.dead) !== 0 : false;
    if (dead) this.deadAt = now;
    const area = this.dwell.update(areaAt(this.map, at.x, at.z), now, now - this.deadAt <= RISE_SECONDS);
    const bodies: Body[] = [];
    for (const [id, a] of actors) {
      bodies.push({
        id,
        monster: a.info.body.type === "Monster" ? a.info.body.kind : null,
        x: a.x,
        z: a.z,
        dead: (a.flags & FLAG.dead) !== 0,
        inTavern: inRoom(this.map.tavern, a.x, a.z),
      });
    }
    const mood = this.situation.update({ now, me: { id: myId, x: at.x, z: at.z, dead }, bodies, tavern: area === "tavern" });
    if (mood.victory) this.music.stinger("victory");
    this.music.update({ area, intensity: mood.intensity, boss: mood.boss, dead: mood.dead, night, rain });
  }
}
