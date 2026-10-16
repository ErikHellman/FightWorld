/** How much the renderer spends on each frame. */
export type Quality = "low" | "medium" | "high";

export const QUALITIES: [Quality, string][] = [
  ["low", "Low"],
  ["medium", "Medium"],
  ["high", "High"],
];

export interface GraphicsLook {
  /** The most device pixels drawn per CSS pixel. */
  pixelRatio: number;
  /** Smoothed edges; the renderer only takes this when it is made, so it applies on the next load. */
  antialias: boolean;
  /** Where the outdoor fog starts and where it hides everything, in metres. */
  fogNear: number;
  fogFar: number;
  /** Nothing past this is drawn; a little beyond the fog, where it could not be seen anyway. */
  drawDistance: number;
}

export const GRAPHICS: Record<Quality, GraphicsLook> = {
  low: { pixelRatio: 1, antialias: false, fogNear: 55, fogFar: 150, drawDistance: 170 },
  medium: { pixelRatio: 1.5, antialias: true, fogNear: 90, fogFar: 230, drawDistance: 260 },
  high: { pixelRatio: 2, antialias: true, fogNear: 110, fogFar: 290, drawDistance: 330 },
};

export function isQuality(value: unknown): value is Quality {
  return QUALITIES.some(([q]) => q === value);
}

/**
 * A guess for a first visit: Low for a device with few cores, or few cores driving a dense screen
 * (most phones); Medium otherwise. Browsers that hide the core count are taken as ordinary.
 */
export function pickQuality(devicePixelRatio: number, cores: number | undefined): Quality {
  const n = cores ?? 8;
  if (n <= 2 || (n <= 4 && devicePixelRatio >= 2)) return "low";
  return "medium";
}

/** The pixel ratio to draw at on this screen. */
export function pixelRatioFor(quality: Quality, devicePixelRatio: number): number {
  return Math.min(devicePixelRatio || 1, GRAPHICS[quality].pixelRatio);
}

/** One line for the frame rate readout. */
export function fpsText(fps: number): string {
  return `${Math.round(fps)} fps`;
}
