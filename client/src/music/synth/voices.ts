/** At most this many music notes sound at once. */
export const MAX_MUSIC_VOICES = 64;

/**
 * Counts the music's notes, sounding and scheduled. A note is let in only if the pool never
 * goes over `max` while it sounds; one that would is skipped, never a sounding one cut.
 */
export class VoicePool {
  private notes: { start: number; end: number }[] = [];

  constructor(private max = MAX_MUSIC_VOICES) {}

  /** Notes sounding at `t`. */
  busy(t: number): number {
    let n = 0;
    for (const note of this.notes) if (note.start <= t && note.end > t) n += 1;
    return n;
  }

  /** Takes a voice for a note from `start` to `end`; false, taking nothing, if the pool would overfill. */
  take(start: number, end: number): boolean {
    // The count only rises when a note starts: check the new note's start and every start within it.
    const checks = [start, ...this.notes.filter((n) => n.start > start && n.start < end).map((n) => n.start)];
    if (checks.some((t) => this.busy(t) >= this.max)) return false;
    this.notes.push({ start, end });
    return true;
  }

  /** Forgets notes over by `now`; returns how many are left. */
  prune(now: number): number {
    this.notes = this.notes.filter((n) => n.end > now);
    return this.notes.length;
  }
}
