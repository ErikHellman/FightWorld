import type { ItemInfo } from "../protocol/ItemInfo";
import type { ItemIcons } from "./itemIcons";
import { RARITY_COLORS } from "./items";

export function button(parent: HTMLElement, className: string, text = ""): HTMLButtonElement {
  const el = document.createElement("button");
  el.className = className;
  el.type = "button";
  // A clicked button must not keep focus, or the next Space (dodge) would click it again.
  el.tabIndex = -1;
  el.onmousedown = (e) => e.preventDefault();
  el.textContent = text;
  parent.append(el);
  return el;
}

function span(parent: HTMLElement, className: string, text: string): HTMLElement {
  const el = document.createElement("span");
  el.className = className;
  el.textContent = text;
  parent.append(el);
  return el;
}

/** The item's picture and name, coloured by its rarity. */
function describe(el: HTMLElement, item: ItemInfo, icons: ItemIcons): void {
  el.style.setProperty("--rarity", RARITY_COLORS[item.rarity]);
  const src = icons.icon(item.model);
  if (src) {
    const img = document.createElement("img");
    img.src = src;
    img.alt = "";
    el.append(img);
  }
  span(el, "name", item.name);
}

/** A cell showing an item and how many, or an empty one with `caption`. */
export function itemCell(
  parent: HTMLElement,
  icons: ItemIcons,
  item: ItemInfo | undefined,
  count: number,
  caption: string,
): HTMLButtonElement {
  const el = button(parent, "inv-cell");
  if (item) {
    describe(el, item, icons);
    if (count > 1) {
      const n = document.createElement("b");
      n.textContent = String(count);
      el.append(n);
    }
  } else {
    el.classList.add("empty");
    el.textContent = caption;
  }
  return el;
}

/** A row offering `item` for its price. */
export function wareRow(parent: HTMLElement, icons: ItemIcons, item: ItemInfo): HTMLButtonElement {
  const el = button(parent, "shop-ware");
  describe(el, item, icons);
  span(el, "kk-gold", `${item.price} gold`);
  return el;
}

/** A panel's heading: its name on a ribbon and the player's gold beside it. */
export function panelHeader(panel: HTMLElement, name: string, gold: number): void {
  const header = document.createElement("header");
  const title = document.createElement("h2");
  title.textContent = name;
  header.append(title);
  span(header, "kk-gold", `${gold} gold`);
  panel.append(header);
}

/** A finger held this long on a cell counts as a right-click. */
export const LONG_PRESS_MS = 500;

/**
 * Calls `onHold` when a finger stays on `el` for a long press, the touch screen's right-click.
 * The finger lifting afterwards is not also a tap, and the browser's own long-press menu is kept away.
 */
export function onLongPress(el: HTMLElement, onHold: () => void): void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let touching = false;
  let fired = false;
  const cancel = () => {
    clearTimeout(timer);
    touching = false;
  };
  el.addEventListener("pointerdown", (e) => {
    fired = false;
    if (e.pointerType !== "touch") return;
    touching = true;
    timer = setTimeout(() => {
      fired = true;
      onHold();
    }, LONG_PRESS_MS);
  });
  el.addEventListener("pointerup", cancel);
  el.addEventListener("pointercancel", cancel);
  el.addEventListener("pointerleave", cancel);
  // Capturing on the element itself runs before its own handlers.
  el.addEventListener(
    "click",
    (e) => {
      if (!fired) return;
      fired = false;
      e.preventDefault();
      e.stopImmediatePropagation();
    },
    { capture: true },
  );
  el.addEventListener(
    "contextmenu",
    (e) => {
      if (!touching && !fired) return;
      e.preventDefault();
      e.stopImmediatePropagation();
    },
    { capture: true },
  );
}
