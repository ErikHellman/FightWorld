import type { SoundId } from "./ids";

export const AMBIENCE_BEDS = ["amb.day", "amb.night", "amb.rain", "amb.tavern", "amb.fire"] as const satisfies readonly SoundId[];
export type BedId = (typeof AMBIENCE_BEDS)[number];

/** What the world sounds like depends on: how dark it is (0 day to 1 night), how hard it rains (0 to 1), and where the player is. */
export interface AmbienceState {
  night: number;
  rain: number;
  indoors: boolean;
  /** In one of the Crypt's rooms: no sky, no tavern, only the torches. */
  underground?: boolean;
}

/** A looping bed that can be turned up and down. */
export interface BedLike {
  setLevel(level: number): void;
  update(): void;
  stop(): void;
}

/** How much of the birds and crickets a downpour leaves. */
const RAIN_HUSH = 0.7;
/** How loud the rain is on the tavern's roof. */
const ROOF = 0.3;
/** How loud the Crypt's torches crackle. */
const TORCHES = 0.4;

/** How loud each bed plays, 0 to 1. */
export function bedLevels(s: AmbienceState): Record<BedId, number> {
  if (s.underground) return { "amb.day": 0, "amb.night": 0, "amb.rain": 0, "amb.tavern": 0, "amb.fire": TORCHES };
  if (s.indoors) return { "amb.day": 0, "amb.night": 0, "amb.rain": s.rain * ROOF, "amb.tavern": 1, "amb.fire": 1 };
  const dry = 1 - RAIN_HUSH * s.rain;
  return { "amb.day": (1 - s.night) * dry, "amb.night": s.night * dry, "amb.rain": s.rain, "amb.tavern": 0, "amb.fire": 0 };
}

/** The world's background: birds by day and crickets by night outside, the rain, and the tavern's murmur and fire. */
export class Ambience {
  private beds: Record<BedId, BedLike>;

  constructor(make: (id: BedId) => BedLike) {
    this.beds = Object.fromEntries(AMBIENCE_BEDS.map((id) => [id, make(id)])) as Record<BedId, BedLike>;
  }

  /** Call every frame. */
  update(state: AmbienceState): void {
    const levels = bedLevels(state);
    for (const id of AMBIENCE_BEDS) {
      this.beds[id].setLevel(levels[id]);
      this.beds[id].update();
    }
  }

  stop(): void {
    for (const id of AMBIENCE_BEDS) this.beds[id].stop();
  }
}
