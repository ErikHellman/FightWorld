import type { DayLengths } from "../protocol/DayLengths";

/** The hour at which dawn begins on the HUD's clock. */
const DAWN_HOUR = 5;

/** The HUD's clock: a mark for sun, moon or rain and the time, a day being 24 hours from dawn at five. */
export function clockText(seconds: number, day: DayLengths, raining: boolean): string {
  const total = day.dawn + day.day + day.dusk + day.night;
  const s = ((seconds % total) + total) % total;
  const minutes = Math.floor((DAWN_HOUR * 60 + (s / total) * 24 * 60) % (24 * 60));
  const two = (n: number) => String(n).padStart(2, "0");
  const mark = raining ? "☂" : s >= total - day.night ? "☾" : "☀";
  return `${mark} ${two(Math.floor(minutes / 60))}:${two(minutes % 60)}`;
}
