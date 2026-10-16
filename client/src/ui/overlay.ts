import type { HitNumber } from "../feel/hits";

export interface ScreenPoint {
  x: number;
  y: number;
  visible: boolean;
}

interface Plate {
  root: HTMLElement;
  fill: HTMLElement;
  status: HTMLElement;
}

/** Things drawn over the 3D view at world positions: nameplates and damage numbers. */
export class Overlay {
  private layer: HTMLElement;
  private plates = new Map<number, Plate>();

  constructor(root: HTMLElement) {
    this.layer = document.createElement("div");
    this.layer.className = "overlay";
    root.append(this.layer);
  }

  plate(id: number, name: string, hostile = false): void {
    const root = document.createElement("div");
    root.className = hostile ? "plate monster" : "plate";
    const label = document.createElement("span");
    label.textContent = name;
    const bar = document.createElement("div");
    const fill = document.createElement("i");
    bar.append(fill);
    const status = document.createElement("em");
    root.append(status, label, bar);
    this.layer.append(root);
    this.plates.set(id, { root, fill, status });
  }

  remove(id: number): void {
    this.plates.get(id)?.root.remove();
    this.plates.delete(id);
  }

  place(id: number, at: ScreenPoint, hpFraction: number, status: string): void {
    const plate = this.plates.get(id);
    if (!plate) return;
    plate.root.hidden = !at.visible;
    plate.root.style.transform = `translate(${at.x}px, ${at.y}px) translate(-50%, -100%)`;
    if (plate.status.textContent !== status) plate.status.textContent = status;
    plate.fill.style.width = `${Math.max(0, Math.min(1, hpFraction)) * 100}%`;
  }

  /** Marks a member of the viewer's party. */
  setAlly(id: number, ally: boolean): void {
    this.plates.get(id)?.root.classList.toggle("ally", ally);
  }

  /** Marks a player the viewer cannot fight, nor be hurt by. */
  setSheltered(id: number, sheltered: boolean): void {
    this.plates.get(id)?.root.classList.toggle("sheltered", sheltered);
  }

  rename(id: number, name: string): void {
    const label = this.plates.get(id)?.root.querySelector("span");
    if (label) label.textContent = name;
  }

  /** Text that rises and fades over a world position: damage numbers, XP, level-ups. */
  float(text: string, at: ScreenPoint, className: string): HTMLElement | null {
    if (!at.visible) return null;
    const el = document.createElement("span");
    el.className = className;
    el.textContent = text;
    el.style.left = `${at.x}px`;
    el.style.top = `${at.y}px`;
    el.addEventListener("animationend", () => el.remove());
    this.layer.append(el);
    return el;
  }

  /** A damage or healing number, styled by who it concerns; blocked hits carry a shield. */
  number(n: HitNumber, at: ScreenPoint): void {
    const el = this.float(n.text, at, `hit ${n.style}`);
    if (el && n.style === "blocked") el.prepend(shieldIcon());
  }

  dispose(): void {
    this.layer.remove();
  }
}

const SVG = "http://www.w3.org/2000/svg";
function shieldIcon(): SVGSVGElement {
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(SVG, "path");
  path.setAttribute("d", "M8 1 L14 3 V8 C14 11.5 11.4 14 8 15 C4.6 14 2 11.5 2 8 V3 Z");
  svg.append(path);
  return svg;
}
