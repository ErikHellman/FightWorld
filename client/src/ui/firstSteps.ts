import type { SettingsStore } from "../feel/settings";
import type { InventoryView } from "../protocol/InventoryView";
import { keyLabel, moveKeysLabel } from "./bindings";

export type StepId = "move" | "slay" | "loot" | "level" | "tavern";

/** The first things a newcomer does, in the order they are shown; the text names the player's own keys. */
export const STEPS: { id: StepId; text: () => string }[] = [
  { id: "move", text: () => `Walk around: ${moveKeysLabel()}, the left stick, or a thumb on the left of the screen` },
  { id: "slay", text: () => "Defeat a monster: hold left click, RT / R2, or Attack" },
  { id: "loot", text: () => `Pick up what it dropped: ${keyLabel("PickUp")}, X / □, or Use` },
  { id: "level", text: () => "Reach level 2" },
  { id: "tavern", text: () => "Find the tavern on the plaza's south side: the safe place to rest, trade and leave" },
];

/** Shown to characters below this level who have not finished or hidden the steps. */
export const FIRST_STEPS_UNTIL_LEVEL = 5;

const key = (name: string) => `fightworld.firstSteps.${name.toLowerCase()}`;

/** Which first steps a character has taken, kept in the browser. */
export class FirstSteps {
  private done = new Set<StepId>();
  hidden = false;

  constructor(
    private store: SettingsStore | null,
    private name: string,
  ) {
    try {
      const saved = JSON.parse(store?.getItem(key(name)) ?? "{}") as { done?: unknown; hidden?: unknown };
      if (Array.isArray(saved.done)) for (const id of saved.done) if (STEPS.some((s) => s.id === id)) this.done.add(id as StepId);
      this.hidden = saved.hidden === true;
    } catch {
      // A broken entry starts the steps over.
    }
  }

  has(id: StepId): boolean {
    return this.done.has(id);
  }

  get finished(): boolean {
    return STEPS.every((s) => this.done.has(s.id));
  }

  /** Marks a step taken; true when that is news. */
  take(id: StepId): boolean {
    if (this.done.has(id)) return false;
    this.done.add(id);
    this.save();
    return true;
  }

  hide(): void {
    this.hidden = true;
    this.save();
  }

  private save(): void {
    try {
      this.store?.setItem(key(this.name), JSON.stringify({ done: [...this.done], hidden: this.hidden }));
    } catch {
      // Without storage the steps last for this visit only.
    }
  }
}

/** The checklist in the corner, drawn from `steps`. */
export function createFirstStepsPanel(root: HTMLElement, steps: FirstSteps) {
  const box = document.createElement("div");
  box.className = "first-steps panel";
  const title = document.createElement("h3");
  title.textContent = "First steps";
  const list = document.createElement("ol");
  const hide = document.createElement("button");
  hide.textContent = "Hide";
  hide.addEventListener("click", () => {
    steps.hide();
    render();
  });
  box.append(title, list, hide);
  root.append(box);

  const render = () => {
    box.hidden = steps.hidden || steps.finished;
    list.replaceChildren(
      ...STEPS.map((s) => {
        const item = document.createElement("li");
        item.textContent = s.text();
        if (steps.has(s.id)) item.className = "done";
        return item;
      }),
    );
  };
  render();
  return {
    take(id: StepId) {
      if (steps.take(id)) render();
    },
    /** Name the keys again, after they were rebound. */
    refresh: render,
    dispose: () => box.remove(),
  };
}

/** Whether the bags or the purse grew: something was picked up (or bought). */
export function gained(before: InventoryView, after: InventoryView): boolean {
  const count = (v: InventoryView) => v.slots.reduce((n, s) => n + (s?.count ?? 0), 0);
  return after.gold > before.gold || count(after) > count(before);
}
