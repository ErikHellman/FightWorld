import type { ScaleName } from "./theory";

// A song is data: tempo, key, two sections of chords, which instrument plays each role by day and
// by night, and the layers that come and go with intensity. client/src/music/songs/ holds them.

/** Where the player is, as the music hears it; each has its own song. */
export const AREAS = ["village", "meadow", "farm", "temple", "graveyard", "wilds", "forestEdge", "tavern"] as const;
export type AreaId = (typeof AREAS)[number];
export const SONG_IDS = [...AREAS, "boss"] as const;
export type SongId = (typeof SONG_IDS)[number];

/** Calm (1), danger (2) and fight (3); in the tavern, how full the room is. */
export type Intensity = 1 | 2 | 3;
/** A is the verse, B the chorus, where the hook is. */
export type SectionId = "A" | "B";

/** A layer's part in the band; each palette says which instrument plays it. */
export const ROLES = ["pad", "keys", "pluck", "lead", "bass", "arp", "drums"] as const;
export type Role = (typeof ROLES)[number];
/** The roles that play notes. */
export type Voiced = Exclude<Role, "drums">;

export const INSTRUMENTS = [
  "pluck",
  "uke",
  "pizz",
  "marimba",
  "bell",
  "musicBox",
  "epiano",
  "supersaw",
  "softPad",
  "lead",
  "bass",
  "subBass",
  "flute",
  "whistle",
] as const;
export type InstrumentId = (typeof INSTRUMENTS)[number];

export const KITS = ["pop", "soft", "brush", "big"] as const;
export type KitId = (typeof KITS)[number];
export const DRUMS = ["kick", "snare", "clap", "hat", "open", "shaker", "cowbell", "rim"] as const;
export type DrumId = (typeof DRUMS)[number];

export const BASS_PATTERNS = ["root-whole", "root-quarters", "root-eighths", "octave-bounce", "root-fifth", "walking", "offbeat", "syncopated"] as const;
export type BassPattern = (typeof BASS_PATTERNS)[number];
export const ARP_PATTERNS = ["up", "down", "up-down", "eighths", "alberti"] as const;
export type ArpPattern = (typeof ARP_PATTERNS)[number];
export const CHORD_PATTERNS = ["sustain", "halves", "quarters", "stab-offbeat", "pulse-eighths", "charleston", "strum"] as const;
export type ChordPattern = (typeof CHORD_PATTERNS)[number];

/** Which instrument plays each role; the drums role names a kit. */
export type Palette = Partial<Record<Voiced, InstrumentId>> & { drums?: KitId };

/** One bar of drums: a 16-step string per drum. */
export type DrumPattern = Partial<Record<DrumId, string>>;

export type Part =
  /** A written line (a verse tune, a figure), looping over its own bars. */
  | { kind: "line"; notes: string }
  /** The song's hook. */
  | { kind: "hook" }
  | { kind: "bass"; pattern: BassPattern; octave?: number }
  | { kind: "arp"; pattern: ArpPattern; octave?: number }
  | { kind: "chords"; pattern: ChordPattern; octave?: number }
  /** `fill` plays on the last bar of each 4-bar phrase; `night` is a half-time pattern for the night. */
  | { kind: "drums"; main: DrumPattern; fill?: DrumPattern; night?: DrumPattern };

export interface Layer {
  role: Role;
  part: Part;
  /** The lowest intensity it plays at. */
  from: Intensity;
  /** Only in this section. */
  section?: SectionId;
  /** Bells and twinkles: dropped at night and in rain. */
  sparkle?: boolean;
  /** How loud, above 0 and at most 1 (default 1). */
  gain?: number;
}

export interface Section {
  /** One chord a bar, looping: "F C Dm Bb". */
  chords: string;
  /** A whole number of 4-bar phrases. */
  bars: number;
}

export interface Song {
  name: string;
  bpm: number;
  /** The tonic, without an octave: "F", "Bb", "F#". */
  key: string;
  scale: ScaleName;
  /** 0 straight to 1 a full triplet shuffle of the off-beats. */
  swing?: number;
  sections: Record<SectionId, Section>;
  day: Palette;
  night: Palette;
  layers: Layer[];
  /** The tune you can hum: section B's lead, and all that plays while dead. */
  hook: string;
  /** One bar that opens the song. */
  pickup?: { role: Voiced; notes: string; drums?: DrumPattern };
}
