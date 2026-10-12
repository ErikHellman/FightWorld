/**
 * Coming back after the server restarts. The server says goodbye with this close code (1012,
 * "Service Restart"); the client then rejoins with the same character and world, waiting a little
 * longer after each failed try, for as long as a deploy may take.
 */
export const RESTART_CLOSE_CODE = 1012;
/** How long to keep trying before going back to the lobby. */
export const RECONNECT_WINDOW_MS = 120_000;
const FIRST_DELAY_MS = 1_000;
const MAX_DELAY_MS = 10_000;

/** How a game ended, as far as coming back is concerned. */
export interface GameEnd {
  reason: string;
  /** The server turned the connection away (a ban, a full world); trying again will not help. */
  rejected: boolean;
  /** The server closed for a restart. */
  restart: boolean;
  /** The server had welcomed the connection before it ended. */
  joined: boolean;
}

/** Whether a game that ended this way, while already coming back from a restart, is worth another try. */
export function worthRetrying(end: GameEnd, reconnecting: boolean): boolean {
  if (end.rejected) return false;
  // While the server is down, every try fails before it is welcomed.
  return end.restart || (reconnecting && !end.joined);
}

/**
 * How long to wait before try number `attempt` (from 0), or null once the window started at
 * `startedAt` has run out. The wait doubles from a second up to ten, never past the window.
 */
export function retryDelay(attempt: number, startedAt: number, now: number): number | null {
  const left = startedAt + RECONNECT_WINDOW_MS - now;
  if (left <= 0) return null;
  return Math.min(FIRST_DELAY_MS * 2 ** attempt, MAX_DELAY_MS, left);
}
