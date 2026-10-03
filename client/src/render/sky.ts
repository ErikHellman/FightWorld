import type { DayLengths } from "../protocol/DayLengths";

/** How the open sky looks at one moment. Colours are 0xrrggbb. */
export interface SkyLook {
  /** The sky and the fog. */
  sky: number;
  sunColor: number;
  /** Strength of the sun, or of the moon. */
  sun: number;
  /** Strength of the light from all around. */
  ambient: number;
  /** 0 in daylight, 1 in the dark: how brightly windows and torches glow. */
  night: number;
}

const DAY: SkyLook = { sky: 0x9fd8f5, sunColor: 0xfff2cc, sun: 1.6, ambient: 1.2, night: 0 };
/** The low sun halfway through dawn and dusk. */
const GOLD: SkyLook = { sky: 0xf3b27a, sunColor: 0xffb070, sun: 1.0, ambient: 0.85, night: 0 };
const NIGHT: SkyLook = { sky: 0x0d1733, sunColor: 0x8fa8ff, sun: 0.3, ambient: 0.42, night: 1 };
const RAIN_SKY = 0x7d8a94;
/** How much of the sun and of the light all around a rain cloud lets through. */
const RAIN_SUN = 0.45;
const RAIN_AMBIENT = 0.8;

const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

export function lerpColor(a: number, b: number, t: number): number {
  const channel = (shift: number) => Math.round(lerp((a >> shift) & 0xff, (b >> shift) & 0xff, t)) << shift;
  return channel(16) | channel(8) | channel(0);
}

function blend(a: SkyLook, b: SkyLook, t: number): SkyLook {
  return {
    sky: lerpColor(a.sky, b.sky, t),
    sunColor: lerpColor(a.sunColor, b.sunColor, t),
    sun: lerp(a.sun, b.sun, t),
    ambient: lerp(a.ambient, b.ambient, t),
    night: lerp(a.night, b.night, t),
  };
}

/** Night to gold in the first half of `t`, gold to day in the second. */
function sunrise(t: number): SkyLook {
  return t < 0.5 ? blend(NIGHT, GOLD, t * 2) : blend(GOLD, DAY, t * 2 - 1);
}

/**
 * The sky `seconds` after dawn began, under `rain` from 0 (clear) to 1 (pouring).
 * Dawn brightens from night through gold to day, dusk goes back the same way.
 */
export function skyAt(seconds: number, day: DayLengths, rain: number): SkyLook {
  const total = day.dawn + day.day + day.dusk + day.night;
  const s = ((seconds % total) + total) % total;
  let look: SkyLook;
  if (s < day.dawn) look = sunrise(s / day.dawn);
  else if (s < day.dawn + day.day) look = DAY;
  else if (s < day.dawn + day.day + day.dusk) look = sunrise(1 - (s - day.dawn - day.day) / day.dusk);
  else look = NIGHT;
  if (rain <= 0) return look;
  // Clouds grey the sky in proportion to how bright it was.
  const grey = lerpColor(look.sky, lerpColor(NIGHT.sky, RAIN_SKY, 1 - look.night), rain);
  return {
    ...look,
    sky: grey,
    sun: look.sun * lerp(1, RAIN_SUN, rain),
    ambient: look.ambient * lerp(1, RAIN_AMBIENT, rain),
  };
}
