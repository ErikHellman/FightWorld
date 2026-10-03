import { describe, expect, it } from "vitest";
import type { EntityInfo } from "../protocol/EntityInfo";
import type { MonsterKind } from "../protocol/MonsterKind";
import { killLine } from "./killFeed";

const player = (name: string): EntityInfo => ({
  id: 1,
  name,
  body: { type: "Player", appearance: { class: "Knight", color_scheme: 0, show_headgear: true, show_back: true } },
  level: 1,
  max_hp: 100,
  weapon: null,
  offhand: null,
});
const monster = (name: string, kind: MonsterKind): EntityInfo => ({
  id: 2,
  name,
  body: { type: "Monster", kind },
  level: 1,
  max_hp: 100,
  weapon: null,
  offhand: null,
});

describe("killLine", () => {
  it("names who slew a player", () => {
    expect(killLine(player("Ada"), player("Bo"))).toBe("Ada was slain by Bo");
    expect(killLine(player("Ada"), monster("Skeleton Minion", "SkeletonMinion"))).toBe("Ada was slain by a Skeleton Minion");
    expect(killLine(player("Ada"), monster("Orc Brute", "OrcBrute"))).toBe("Ada was slain by an Orc Brute");
    expect(killLine(player("Ada"), monster("Black Knight", "BlackKnight"))).toBe("Ada was slain by the Black Knight");
  });

  it("a death without a killer is just a death", () => {
    expect(killLine(player("Ada"), null)).toBe("Ada died");
  });

  it("tells of bosses a player brought down, and of no other monster", () => {
    expect(killLine(monster("Black Knight", "BlackKnight"), player("Bo"))).toBe("Bo slew the Black Knight");
    expect(killLine(monster("Skeleton Golem", "SkeletonGolem"), player("Bo"))).toBe("Bo slew the Skeleton Golem");
    expect(killLine(monster("Necromancer", "Necromancer"), player("Bo"))).toBe("Bo slew the Necromancer");
    expect(killLine(monster("Orc Brute", "OrcBrute"), player("Bo"))).toBeNull();
    expect(killLine(monster("Black Knight", "BlackKnight"), monster("Orc Brute", "OrcBrute"))).toBeNull();
    expect(killLine(monster("Black Knight", "BlackKnight"), null)).toBeNull();
  });
});
