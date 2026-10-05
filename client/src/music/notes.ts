import { noteNumber } from "./theory";

// The songs' written parts. A line is 16 tokens a bar, bars split by "|": a note name starts a
// note, "-" holds the one before (across a bar line too), "." rests. A drum string is 16
// characters: "x" a hit, "X" an accent, "." nothing.

/** Steps (16ths) in a bar. */
export const STEPS = 16;
/** Share of its written length a note sounds, so repeated notes are heard apart. */
export const LEGATO = 0.92;

/** A note of a line: on `step` (16ths from the line's start), `steps` long. */
export interface LineNote {
  step: number;
  steps: number;
  midi: number;
}

export interface Line {
  bars: number;
  notes: LineNote[];
}

/** Reads a line; throws, saying what is wrong, if it is not one. */
export function parseLine(text: string): Line {
  const bars = text.split("|").map((bar) => bar.trim().split(/\s+/).filter((token) => token.length > 0));
  bars.forEach((tokens, i) => {
    if (tokens.length !== STEPS) throw new Error(`bar ${i + 1} has ${tokens.length} steps, not ${STEPS}`);
  });
  const notes: LineNote[] = [];
  let current: LineNote | null = null;
  bars.flat().forEach((token, step) => {
    if (token === "-") {
      if (!current) throw new Error(`step ${step + 1} holds nothing`);
      current.steps += 1;
      return;
    }
    current = null;
    if (token === ".") return;
    const midi = noteNumber(token);
    if (midi === null) throw new Error(`"${token}" is not a note`);
    current = { step, steps: 1, midi };
    notes.push(current);
  });
  return { bars: bars.length, notes };
}

/** A drum hit on `step` of a bar. */
export interface Hit {
  step: number;
  accent: boolean;
}

/** Reads one bar of one drum; throws, saying what is wrong, if it is not one. */
export function parseHits(text: string): Hit[] {
  if (text.length !== STEPS) throw new Error(`"${text}" is ${text.length} steps, not ${STEPS}`);
  const hits: Hit[] = [];
  [...text].forEach((c, step) => {
    if (c === "x" || c === "X") hits.push({ step, accent: c === "X" });
    else if (c !== ".") throw new Error(`"${c}" is not a drum step (x, X or .)`);
  });
  return hits;
}
