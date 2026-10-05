import { type Line, parseHits, parseLine } from "./notes";
import { DRUMS, type DrumPattern, type Layer, type Role, type SectionId, type Song } from "./song";
import { inScale, noteName, parseChord, pitchClass } from "./theory";

/** Everything wrong with a song, one sentence each; empty when it is fine to play. */
export function validateSong(song: Song): string[] {
  const problems: string[] = [];
  const attempt = <T>(what: string, read: () => T): T | null => {
    try {
      return read();
    } catch (error) {
      problems.push(`${what}: ${(error as Error).message}`);
      return null;
    }
  };
  if (!(song.bpm >= 60 && song.bpm <= 180)) problems.push(`tempo ${song.bpm} is not between 60 and 180`);
  if (song.swing !== undefined && !(song.swing >= 0 && song.swing <= 1)) problems.push(`swing ${song.swing} is not between 0 and 1`);
  const key = pitchClass(song.key);
  if (key === null) problems.push(`key "${song.key}" is not a note name`);
  const inKey = (what: string, line: Line) => {
    if (key === null) return;
    for (const n of line.notes) {
      if (!inScale(n.midi, key, song.scale)) problems.push(`${what}: ${noteName(n.midi)} is not in ${song.key} ${song.scale}`);
    }
  };
  const checkDrums = (what: string, pattern: DrumPattern) => {
    if (Object.keys(pattern).length === 0) problems.push(`${what}: no drums`);
    for (const [drum, steps] of Object.entries(pattern)) {
      if (!(DRUMS as readonly string[]).includes(drum)) problems.push(`${what}: "${drum}" is not a drum`);
      else attempt(`${what} ${drum}`, () => parseHits(steps ?? ""));
    }
  };

  for (const id of ["A", "B"] as const) {
    const section = song.sections[id];
    const chords = section.chords.trim().split(/\s+/);
    if (!(section.bars > 0 && section.bars % 4 === 0)) problems.push(`section ${id} has ${section.bars} bars, not a whole number of 4-bar phrases`);
    for (const chord of chords) if (!parseChord(chord)) problems.push(`section ${id}: "${chord}" is not a chord`);
    if (section.bars % chords.length !== 0) problems.push(`section ${id}: ${chords.length} chords do not divide its ${section.bars} bars`);
  }

  const roles = new Set<Role>(song.layers.map((layer) => layer.role));
  if (song.pickup) {
    roles.add(song.pickup.role);
    if (song.pickup.drums) roles.add("drums");
  }
  for (const [name, palette] of [["day", song.day], ["night", song.night]] as const) {
    for (const role of roles) if (!palette[role]) problems.push(`the ${name} palette has nothing for ${role}`);
  }

  const hook = attempt("hook", () => parseLine(song.hook));
  if (hook) inKey("hook", hook);

  const checkLayer = (what: string, layer: Layer) => {
    const { part } = layer;
    if ((part.kind === "drums") !== (layer.role === "drums")) problems.push(`${what}: drums parts and the drums role go together`);
    if (layer.gain !== undefined && !(layer.gain > 0 && layer.gain <= 1)) problems.push(`${what}: gain ${layer.gain} is not above 0 and at most 1`);
    const sections: SectionId[] = layer.section ? [layer.section] : ["A", "B"];
    if (part.kind === "line" || part.kind === "hook") {
      const line = part.kind === "hook" ? hook : attempt(what, () => parseLine(part.notes));
      if (!line) return;
      if (part.kind === "line") inKey(what, line);
      for (const id of sections) {
        const bars = song.sections[id].bars;
        if (bars % line.bars !== 0) problems.push(`${what}: its ${line.bars} bars do not divide section ${id}'s ${bars}`);
      }
    } else if (part.kind === "drums") {
      checkDrums(`${what} main`, part.main);
      if (part.fill) checkDrums(`${what} fill`, part.fill);
      if (part.night) checkDrums(`${what} night`, part.night);
    } else if (part.octave !== undefined && !(Number.isInteger(part.octave) && part.octave >= 1 && part.octave <= 6)) {
      problems.push(`${what}: octave ${part.octave} is not 1 to 6`);
    }
  };
  song.layers.forEach((layer, i) => checkLayer(`layer ${i + 1} (${layer.role})`, layer));
  if (!song.layers.some((layer) => layer.part.kind === "hook" && layer.section === "B")) problems.push("no layer plays the hook in section B");

  if (song.pickup) {
    const pickup = attempt("pickup", () => parseLine(song.pickup!.notes));
    if (pickup && pickup.bars !== 1) problems.push(`the pickup is ${pickup.bars} bars, not 1`);
    if (pickup) inKey("pickup", pickup);
    if (song.pickup.drums) checkDrums("pickup drums", song.pickup.drums);
  }
  return problems;
}
