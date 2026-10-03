import type { ClassId } from "../protocol/ClassId";
import type { ClientMsg } from "../protocol/ClientMsg";
import type { InventoryView } from "../protocol/InventoryView";
import type { ItemInfo } from "../protocol/ItemInfo";
import { RARITY_COLORS, buyable, forSale } from "./items";

export interface ShopPanel {
  render(view: InventoryView, items: ItemInfo[], cls: ClassId): void;
  /** Opens or closes the panel; returns whether it is now open. */
  toggle(): boolean;
  close(): void;
  readonly open: boolean;
  dispose(): void;
}

const REFUSED = { gold: "Not enough gold", room: "No room in your bags" };

function button(parent: HTMLElement, className: string, text: string): HTMLButtonElement {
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

/** The innkeeper: buy wares, sell what is in the bags one at a time, or leave the game safely. */
export function createShopPanel(root: HTMLElement, send: (msg: ClientMsg) => void): ShopPanel {
  const panel = document.createElement("div");
  panel.className = "inv-panel shop-panel";
  panel.hidden = true;
  root.append(panel);

  return {
    render: (view, items, cls) => {
      panel.replaceChildren();
      const title = document.createElement("h2");
      title.textContent = `The innkeeper \u2014 you have ${view.gold} gold`;
      panel.append(title);
      const wares = document.createElement("div");
      wares.className = "shop-wares";
      panel.append(wares);
      for (const item of forSale(items, cls)) {
        const el = button(wares, "shop-ware", `${item.name} \u2014 ${item.price} gold`);
        el.style.borderColor = RARITY_COLORS[item.rarity];
        const verdict = buyable(item, view, items);
        el.disabled = verdict !== "ok";
        el.title = verdict === "ok" ? `${item.effect}\nClick to buy` : REFUSED[verdict];
        el.onclick = () => send({ type: "Buy", item: item.id });
      }
      const sell = document.createElement("h3");
      sell.textContent = "Sell (click an item, one at a time)";
      panel.append(sell);
      const bags = document.createElement("div");
      bags.className = "inv-bags";
      panel.append(bags);
      view.slots.forEach((stack, i) => {
        const item = stack ? items[stack.item] : undefined;
        const el = button(bags, item ? "inv-cell" : "inv-cell empty", item ? item.name : "");
        if (!item || !stack) return;
        el.style.borderColor = RARITY_COLORS[item.rarity];
        el.title = `Sell ${item.name} for ${item.value} gold`;
        if (stack.count > 1) {
          const n = document.createElement("b");
          n.textContent = String(stack.count);
          el.append(n);
        }
        el.onclick = () => send({ type: "Sell", slot: i });
      });
      const leave = button(panel, "shop-leave", "Leave the game");
      leave.title = "Your character rests here; everything you carry is saved.";
      leave.onclick = () => send({ type: "LeaveGame" });
      const help = document.createElement("p");
      help.textContent = "F or click the world: close";
      panel.append(help);
    },
    toggle: () => {
      panel.hidden = !panel.hidden;
      return !panel.hidden;
    },
    close: () => {
      panel.hidden = true;
    },
    get open() {
      return !panel.hidden;
    },
    dispose: () => panel.remove(),
  };
}
