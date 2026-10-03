import { BTN, ButtonEdges, DPAD, StickDir, readPad } from "../game/gamepad";

/**
 * Lets a pad walk a column of buttons: up and down move the focus, the bottom face button clicks.
 * Returns a function that stops listening.
 */
export function padMenu(buttons: HTMLElement[]): () => void {
  const edges = new ButtonEdges();
  const stick = new StickDir();
  let frame = 0;
  let index = 0;
  /** The ring shows only once a pad is around; the mouse has its own pointer. */
  let ring = false;

  const mark = () => buttons.forEach((b, j) => b.classList.toggle("pad-focus", ring && j === index));
  const focus = (i: number) => {
    index = i;
    mark();
    buttons[i]?.focus();
  };

  const step = () => {
    frame = requestAnimationFrame(step);
    const pad = readPad();
    if (!pad) {
      edges.reset();
      return;
    }
    if (!ring) {
      ring = true;
      mark();
    }
    const { down } = edges.update(pad.buttons.map((b) => b.pressed));
    const dirs = DPAD.filter(([button]) => down.has(button)).map(([, dir]) => dir);
    const pushed = stick.update(pad.axes[0] ?? 0, pad.axes[1] ?? 0);
    if (pushed) dirs.push(pushed);
    for (const dir of dirs) {
      if (dir === "Up") focus(Math.max(0, index - 1));
      else if (dir === "Down") focus(Math.min(buttons.length - 1, index + 1));
    }
    if (down.has(BTN.South)) buttons[index]?.click();
  };

  // Focus follows the mouse and keyboard too, so the pad carries on from wherever they left it.
  const follow = (e: FocusEvent) => {
    const i = buttons.indexOf(e.target as HTMLElement);
    if (i >= 0) focus(i);
  };
  for (const b of buttons) b.addEventListener("focus", follow);
  focus(0);
  frame = requestAnimationFrame(step);

  return () => {
    cancelAnimationFrame(frame);
    for (const b of buttons) {
      b.removeEventListener("focus", follow);
      b.classList.remove("pad-focus");
    }
  };
}
