import { describe, expect, it } from "vitest";
import { type GameEnd, RECONNECT_WINDOW_MS, RESTART_CLOSE_CODE, retryDelay, worthRetrying } from "./reconnect";

const end = (how: Partial<GameEnd>): GameEnd => ({ reason: "", rejected: false, restart: false, joined: true, ...how });

describe("coming back after a restart", () => {
  it("uses the standard Service Restart close code", () => {
    expect(RESTART_CLOSE_CODE).toBe(1012);
  });

  it("tries again when the server restarts, but not after an ordinary disconnect or a refusal", () => {
    expect(worthRetrying(end({ restart: true }), false)).toBe(true);
    expect(worthRetrying(end({}), false)).toBe(false);
    expect(worthRetrying(end({ rejected: true, joined: false }), false)).toBe(false);
  });

  it("keeps trying while the server is still down, until it is welcomed or refused", () => {
    expect(worthRetrying(end({ joined: false }), true)).toBe(true);
    expect(worthRetrying(end({ rejected: true, joined: false }), true)).toBe(false);
    expect(worthRetrying(end({ joined: true }), true)).toBe(false);
    expect(worthRetrying(end({ joined: true, restart: true }), true)).toBe(true);
  });

  it("waits longer after each try, up to ten seconds", () => {
    const waits = [0, 1, 2, 3, 4, 5].map((tries) => retryDelay(tries, 0, 0));
    expect(waits).toEqual([1000, 2000, 4000, 8000, 10000, 10000]);
  });

  it("gives up once the window has passed, and never waits past it", () => {
    expect(retryDelay(4, 0, RECONNECT_WINDOW_MS - 500)).toBe(500);
    expect(retryDelay(0, 0, RECONNECT_WINDOW_MS)).toBeNull();
    expect(RECONNECT_WINDOW_MS).toBe(120_000);
  });
});
