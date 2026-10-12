import type { GameCommand } from "../game/input";
import { type StickView, TOUCH_MENU, type TouchButton, isTouchButton } from "../game/touch";
import { button } from "./cells";

export interface TouchControls {
  /** Show the controls while the player plays by touch, hide them otherwise. */
  setActive(active: boolean): void;
  /** Draw the stick where the thumb is, or hide it. */
  drawStick(stick: StickView | null): void;
  dispose(): void;
}

/**
 * What a touch screen adds to the HUD: every `[data-touch]` element under `root` (the skill bar's
 * slots and its touch-only buttons) presses its button for as long as a finger is on it, the stick
 * is drawn where the left thumb landed, and a ☰ button opens a sheet with what has no button of its own.
 */
export function createTouchControls(
  root: HTMLElement,
  press: (button: TouchButton, down: boolean) => void,
  command: (command: GameCommand) => void,
): TouchControls {
  const base = document.createElement("div");
  base.className = "touch-stick";
  base.hidden = true;
  const knob = document.createElement("div");
  base.append(knob);

  const menu = button(root, "touch-menu", "☰");
  menu.title = "Menu";
  menu.hidden = true;
  const sheet = document.createElement("div");
  sheet.className = "touch-sheet";
  sheet.hidden = true;
  for (const [cmd, text] of TOUCH_MENU) {
    const item = button(sheet, "", text);
    item.onclick = () => {
      sheet.hidden = true;
      command(cmd);
    };
  }
  root.append(base, sheet);
  menu.onclick = () => {
    sheet.hidden = !sheet.hidden;
  };

  /** Which finger holds which button, so each lets go of its own whatever it slides over. */
  const held = new Map<number, TouchButton>();
  const listeners = new AbortController();
  const signal = listeners.signal;
  // A touch anywhere else puts the sheet away.
  window.addEventListener(
    "pointerdown",
    (e) => {
      const target = e.target as Node | null;
      if (!sheet.hidden && !sheet.contains(target) && !menu.contains(target)) sheet.hidden = true;
    },
    { capture: true, signal },
  );
  root.addEventListener(
    "pointerdown",
    (e) => {
      const el = (e.target as Element | null)?.closest<HTMLElement>("[data-touch]");
      const name = el?.dataset.touch;
      if (!el || !isTouchButton(name) || held.has(e.pointerId)) return;
      // Neither a long press's menu nor made-up mouse events.
      e.preventDefault();
      held.set(e.pointerId, name);
      el.classList.add("pressed");
      press(name, true);
      const letGo = (up: PointerEvent) => {
        if (up.pointerId !== e.pointerId) return;
        window.removeEventListener("pointerup", letGo);
        window.removeEventListener("pointercancel", letGo);
        held.delete(e.pointerId);
        el.classList.remove("pressed");
        press(name, false);
      };
      window.addEventListener("pointerup", letGo, { signal });
      window.addEventListener("pointercancel", letGo, { signal });
    },
    { signal },
  );

  return {
    setActive: (active) => {
      menu.hidden = !active;
      if (!active) {
        sheet.hidden = true;
        base.hidden = true;
      }
    },
    drawStick: (stick) => {
      base.hidden = stick === null;
      if (!stick) return;
      base.style.translate = `${stick.origin.x}px ${stick.origin.y}px`;
      knob.style.translate = `${stick.knob.x - stick.origin.x}px ${stick.knob.y - stick.origin.y}px`;
    },
    dispose: () => {
      listeners.abort();
      for (const name of held.values()) press(name, false);
      held.clear();
      base.remove();
      menu.remove();
      sheet.remove();
    },
  };
}
