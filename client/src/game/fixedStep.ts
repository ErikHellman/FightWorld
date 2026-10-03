/** Splits accumulated time into fixed steps. A backlog beyond maxSteps is discarded. */
export function consumeSteps(accumulated: number, dt: number, maxSteps: number): { steps: number; remainder: number } {
  const steps = Math.floor(accumulated / dt);
  if (steps > maxSteps) return { steps: maxSteps, remainder: 0 };
  return { steps, remainder: accumulated - steps * dt };
}
