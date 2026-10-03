import type { Appearance } from "../protocol/Appearance";

// Mesh names in the KayKit Adventurers models are "<Class>_<Part>".
const HEADGEAR = /_(Helmet|HelmetVisor|Hat|BearHat|Goggles)$/;
const BACK = /_(Cape|Backpack|Quiver)$/;

/** Whether a mesh of a character model is shown for this look. */
export function partVisible(nodeName: string, look: Pick<Appearance, "show_headgear" | "show_back">): boolean {
  if (HEADGEAR.test(nodeName)) return look.show_headgear;
  if (BACK.test(nodeName)) return look.show_back;
  return true;
}
