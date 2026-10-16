import { describe, expect, it } from "vitest";
import type { DamageEvent } from "../feel/hits";
import type { MonsterKind } from "../protocol/MonsterKind";
import { FLAG } from "../ui/status";
import { CRYPT } from "../world/cryptFixture";
import { TAVERN } from "../world/tavernFixture";
import type { AreaMap } from "./area";
import type { MusicState } from "./conductor";
import { type Actor, MusicDirector, type MusicOut } from "./director";
import type { StingerKind } from "./stinger";

class Listener implements MusicOut {
  readonly states: MusicState[] = [];
  readonly stingers: StingerKind[] = [];
  update(state: MusicState): void {
    this.states.push(state);
  }
  stinger(kind: StingerKind): void {
    this.stingers.push(kind);
  }
}

const MAP: AreaMap = {
  radius: 250,
  zones: [
    { kind: "Village", x: 0, z: 0, radius: 40 },
    { kind: "Farm", x: 95, z: 70, radius: 38 },
  ],
  tavern: TAVERN,
  crypt: CRYPT,
};

/** Everyone is on stage. */
const ALL = () => true;

const actor = (kind: MonsterKind | null, x: number, z: number, flags = 0): Actor => ({
  info: {
    id: 0,
    name: "",
    body: kind ? { type: "Monster", kind } : { type: "Player", appearance: { class: "Knight", color_scheme: 0, show_headgear: true, show_back: true } },
    level: 1,
    max_hp: 100,
    weapon: null,
    offhand: null,
  },
  flags,
  x,
  z,
});

describe("MusicDirector", () => {
  it("tells the music the area, the fight, the boss and the sky", () => {
    const music = new Listener();
    const director = new MusicDirector(music, MAP, ALL);
    const actors = new Map([
      [1, actor(null, 0, 0)],
      [2, actor("BlackKnight", 20, 0)],
    ]);
    director.update(0, 1, { x: 0, z: 0 }, actors, 0.7, 0.2);
    expect(music.states.at(-1)).toEqual({ area: "village", intensity: 1, boss: true, dead: false, night: 0.7, rain: 0.2 });
    director.hit({ attacker: 2, target: 1, x: 0, z: 0 } as unknown as DamageEvent, 1, { x: 0, z: 0 }, 1);
    director.update(1, 1, { x: 0, z: 0 }, actors, 0.7, 0.2);
    expect(music.states.at(-1)?.intensity).toBe(3);
  });

  it("knows the player is dead from their flags, and cheers when the boss falls", () => {
    const music = new Listener();
    const director = new MusicDirector(music, MAP, ALL);
    director.update(0, 1, { x: 0, z: 0 }, new Map([[1, actor(null, 0, 0)], [2, actor("BlackKnight", 20, 0)]]), 0, 0);
    director.update(1, 1, { x: 0, z: 0 }, new Map([[1, actor(null, 0, 0, FLAG.dead)], [2, actor("BlackKnight", 20, 0, FLAG.dead)]]), 0, 0);
    expect(music.states.at(-1)?.dead).toBe(true);
    expect(music.stingers).toEqual(["victory"]);
  });

  it("counts the players in the tavern room", () => {
    const music = new Listener();
    const director = new MusicDirector(music, MAP, ALL);
    const actors = new Map([1, 2, 3].map((id) => [id, actor(null, TAVERN.x + id, TAVERN.z)] as const));
    director.update(0, 1, { x: TAVERN.x + 1, z: TAVERN.z }, actors, 0, 0);
    expect(music.states.at(-1)).toMatchObject({ area: "tavern", intensity: 2 });
  });

  it("after rising, the new area's song comes at once", () => {
    const music = new Listener();
    const director = new MusicDirector(music, MAP, ALL);
    const at = (x: number, z: number, flags: number) => new Map([[1, actor(null, x, z, flags)]]);
    director.update(0, 1, { x: 95, z: 70 }, at(95, 70, 0), 0, 0);
    director.update(1, 1, { x: 95, z: 70 }, at(95, 70, FLAG.dead), 0, 0);
    director.update(5.9, 1, { x: 95, z: 70 }, at(95, 70, FLAG.dead), 0, 0);
    // Risen in the village: no 3 s wait in the farm's song.
    director.update(6, 1, { x: 0, z: 0 }, at(0, 0, 0), 0, 0);
    expect(music.states.at(-1)).toMatchObject({ area: "village", dead: false });
    // Out of the rising window the dwell is back.
    director.update(8, 1, { x: 95, z: 70 }, at(95, 70, 0), 0, 0);
    expect(music.states.at(-1)?.area).toBe("village");
  });

  it("pays no heed to fighters off stage: unseen monsters wait at the origin, and a player who left the tavern is gone", () => {
    const music = new Listener();
    const seen = new Set([1]);
    const director = new MusicDirector(music, MAP, (id) => seen.has(id));
    const actors = new Map([
      [1, actor(null, 4, 0)],
      [2, actor("BlackKnight", 0, 0)],
      [3, actor("SkeletonMinion", 0, 0)],
    ]);
    director.update(0, 1, { x: 4, z: 0 }, actors, 0, 0);
    expect(music.states.at(-1)).toMatchObject({ area: "village", intensity: 1, boss: false });
    seen.add(2);
    director.update(1, 1, { x: 4, z: 0 }, actors, 0, 0);
    expect(music.states.at(-1)?.boss).toBe(true);

    const tavern = new Listener();
    const inRoom = new Map([1, 2, 3].map((id) => [id, actor(null, TAVERN.x + id, TAVERN.z)] as const));
    new MusicDirector(tavern, MAP, (id) => id !== 3).update(0, 1, { x: TAVERN.x + 1, z: TAVERN.z }, inRoom, 0, 0);
    expect(tavern.states.at(-1)).toMatchObject({ area: "tavern", intensity: 2 });
    const alone = new Listener();
    new MusicDirector(alone, MAP, (id) => id === 1).update(0, 1, { x: TAVERN.x + 1, z: TAVERN.z }, inRoom, 0, 0);
    expect(alone.states.at(-1)).toMatchObject({ area: "tavern", intensity: 1 });
  });
});
