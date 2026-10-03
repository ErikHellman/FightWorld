import { describe, expect, it } from "vitest";
import { ActionQueue } from "./actionQueue";

describe("ActionQueue", () => {
  it("is empty by default", () => {
    expect(new ActionQueue().take()).toBe("None");
  });

  it("delivers a press exactly once", () => {
    const q = new ActionQueue();
    q.press("Skill2");
    expect(q.take()).toBe("Skill2");
    expect(q.take()).toBe("None");
  });

  it("repeats the attack while it is held", () => {
    const q = new ActionQueue();
    q.holdAttack(true);
    expect(q.take()).toBe("Attack");
    expect(q.take()).toBe("Attack");
    q.holdAttack(false);
    expect(q.take()).toBe("None");
  });

  it("a click shorter than one input step still attacks once", () => {
    const q = new ActionQueue();
    q.holdAttack(true);
    q.holdAttack(false);
    expect(q.take()).toBe("Attack");
    expect(q.take()).toBe("None");
  });

  it("lets a skill pressed during a held attack go first", () => {
    const q = new ActionQueue();
    q.holdAttack(true);
    q.press("Dodge");
    expect(q.take()).toBe("Dodge");
    expect(q.take()).toBe("Attack");
  });

  it("keeps only the latest press", () => {
    const q = new ActionQueue();
    q.press("Skill1");
    q.press("Skill3");
    expect(q.take()).toBe("Skill3");
  });
});
