/** Keeps movement off after a door passage until every movement key has been let go. */
export class MovementHold {
  private held = false;

  /** Start holding: movement stays off until a read finds no key down. */
  hold(): void {
    this.held = true;
  }

  /** Whether movement may go through now, given whether any movement key is down. */
  allows(anyDown: boolean): boolean {
    if (!anyDown) this.held = false;
    return !this.held;
  }
}
