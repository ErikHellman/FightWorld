import { describe, expect, it } from "vitest";
import { frequency, inScale, keyShift, nearest, noteName, noteNumber, parseChord, pitchClass, voicing } from "./theory";

describe("theory", () => {
  it("reads note names as MIDI numbers, and back", () => {
    expect(noteNumber("C4")).toBe(60);
    expect(noteNumber("A4")).toBe(69);
    expect(noteNumber("F#5")).toBe(78);
    expect(noteNumber("Bb3")).toBe(58);
    for (const bad of ["H4", "C", "c4", "C#", "C10", "Cb", "", "C-1"]) expect(noteNumber(bad), bad).toBeNull();
    expect(noteName(78)).toBe("F#5");
    expect(noteName(60)).toBe("C4");
  });

  it("reads pitch classes, and A4 is 440 Hz", () => {
    expect(pitchClass("C")).toBe(0);
    expect(pitchClass("F#")).toBe(6);
    expect(pitchClass("Bb")).toBe(10);
    expect(pitchClass("Cb")).toBe(11);
    expect(pitchClass("X")).toBeNull();
    expect(frequency(69)).toBeCloseTo(440);
    expect(frequency(81)).toBeCloseTo(880);
  });

  it("reads chord symbols", () => {
    expect(parseChord("C")).toEqual({ root: 0, tones: [0, 4, 7] });
    expect(parseChord("Am")).toEqual({ root: 9, tones: [0, 3, 7] });
    expect(parseChord("Bbmaj7")).toEqual({ root: 10, tones: [0, 4, 7, 11] });
    expect(parseChord("F#m7")).toEqual({ root: 6, tones: [0, 3, 7, 10] });
    expect(parseChord("Gsus4")?.tones).toEqual([0, 5, 7]);
    expect(parseChord("Cadd9")?.tones).toEqual([0, 4, 7, 14]);
    for (const bad of ["H", "Cmaj", "Am/E", "", "Cconstructor"]) expect(parseChord(bad), bad).toBeNull();
  });

  it("voices a chord in close position round a centre", () => {
    expect(nearest(0, 66)).toBe(60);
    expect(nearest(11, 66)).toBe(71);
    expect(voicing(parseChord("C")!, 66)).toEqual([60, 64, 67]);
    expect(voicing(parseChord("G")!, 66)).toEqual([62, 67, 71]);
    expect(voicing(parseChord("Am7")!, 66)).toEqual([60, 64, 67, 69]);
  });

  it("knows which notes are in a scale", () => {
    expect(inScale(noteNumber("F#4")!, pitchClass("G")!, "major")).toBe(true);
    expect(inScale(noteNumber("F4")!, pitchClass("G")!, "major")).toBe(false);
    expect(inScale(noteNumber("G#4")!, pitchClass("A")!, "harmonicMinor")).toBe(true);
    expect(inScale(noteNumber("Ab4")!, pitchClass("Eb")!, "pentatonic")).toBe(false);
  });

  it("moves C to a key the shorter way", () => {
    expect(keyShift(0)).toBe(0);
    expect(keyShift(5)).toBe(5);
    expect(keyShift(6)).toBe(6);
    expect(keyShift(7)).toBe(-5);
    expect(keyShift(10)).toBe(-2);
  });
});
