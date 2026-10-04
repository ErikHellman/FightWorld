import { describe, expect, it } from "vitest";
import type { LogEntry } from "../protocol/LogEntry";
import type { LogName } from "../protocol/LogName";
import { isNews, logParts } from "./worldLog";

const player = (name: string): LogName => ({ name, kind: "Player" });
const monster = (name: string): LogName => ({ name, kind: "Monster" });
const boss = (name: string): LogName => ({ name, kind: "Boss" });
const kill = (killer: LogName, victim: LogName): LogEntry => ({ type: "Kill", killer, victim });
/** The line as it reads on screen. */
const text = (entry: LogEntry) =>
  logParts(entry)
    .map((part) => (typeof part === "string" ? part : part.name))
    .join("");

describe("logParts", () => {
  it("names who slew a player", () => {
    expect(text(kill(player("Bo"), player("Ada")))).toBe("Ada was slain by Bo");
    expect(text(kill(monster("Skeleton Minion"), player("Ada")))).toBe("Ada was slain by a Skeleton Minion");
    expect(text(kill(monster("Orc Brute"), player("Ada")))).toBe("Ada was slain by an Orc Brute");
    expect(text(kill(boss("Black Knight"), player("Ada")))).toBe("Ada was slain by the Black Knight");
  });

  it("names what a player slew", () => {
    expect(text(kill(player("Bo"), monster("Orc Brute")))).toBe("Bo slew an Orc Brute");
    expect(text(kill(player("Bo"), boss("Necromancer")))).toBe("Bo slew the Necromancer");
  });

  it("keeps the names apart from the words, so they can be styled", () => {
    const [ada, minion] = [player("Ada"), monster("Skeleton Minion")];
    expect(logParts(kill(ada, minion))).toEqual([ada, " slew a ", minion]);
  });
});

describe("isNews", () => {
  it("is every player's death and every boss brought down, and no other kill", () => {
    expect(isNews(kill(monster("Orc Brute"), player("Ada")))).toBe(true);
    expect(isNews(kill(player("Bo"), player("Ada")))).toBe(true);
    expect(isNews(kill(player("Bo"), boss("Black Knight")))).toBe(true);
    expect(isNews(kill(player("Bo"), monster("Orc Brute")))).toBe(false);
  });
});
