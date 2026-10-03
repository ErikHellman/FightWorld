import type { Action } from "../protocol/Action";

/** Turns key and mouse presses into at most one action per input step. */
export class ActionQueue {
  private pressed: Action = "None";
  private attackHeld = false;

  /** A skill or dodge key went down. */
  press(action: Action): void {
    this.pressed = action;
  }

  /** The attack button went down or up. A click always attacks at least once. */
  holdAttack(held: boolean): void {
    this.attackHeld = held;
    if (held && this.pressed === "None") this.pressed = "Attack";
  }

  /** The action for this input step. */
  take(): Action {
    const action = this.pressed !== "None" ? this.pressed : this.attackHeld ? "Attack" : "None";
    this.pressed = "None";
    return action;
  }
}
