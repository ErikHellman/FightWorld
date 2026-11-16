import * as Vaka from "@hellsoft/vaka-browser";
import { installFeedback, showFeedback } from "@hellsoft/vaka-browser/feedback";

/**
 * Crash reporting, analytics and player feedback through Vaka (the fightworld-web project).
 *
 * Uncaught errors, pageviews and page-load performance are sent by the SDK; `track` adds the
 * game's own events. Nothing is sent from localhost, so local play stays out of the numbers.
 */

declare const __APP_RELEASE__: string;

/** The project's ingest key. It only lets a client send to the project, so it may ship in the page. */
const KEY = "vk_42394c0c99e86ce50095feb9ff5a47fa";
const ENDPOINT = "https://vaka.fly.dev";
/** How long after a crash prompt the next one may come, so a broken frame does not nag every minute. */
const CRASH_PROMPT_GAP_MS = 10 * 60_000;

/** Draws the game once more, so a screenshot taken right after has the world in it. */
let redraw: (() => void) | null = null;
let lastCrashPrompt = -Infinity;

/** Starts the SDK and the feedback dialog. Call once, before anything else runs. */
export function startTelemetry(): void {
  Vaka.init({
    key: KEY,
    endpoint: ENDPOINT,
    release: __APP_RELEASE__,
    environment: "production",
    ignoreLocalhost: true,
    // Page load, Web Vitals and request timings for one visit in ten.
    tracesSampleRate: 0.1,
  });
  if (!Vaka.isActive()) return;
  installFeedback({
    // The game has its own buttons for it, in the lobby and the settings; a floating one would sit over the HUD.
    button: false,
    // Asked by `promptAfterCrash` instead, which draws the world first.
    crashPrompt: false,
    screenshot: true,
    askEmail: true,
    accent: "#4fa63a",
    strings: {
      title: "Send feedback",
      crashTitle: "Something went wrong",
      crashIntro: "The game hit an error and we have been told. What were you doing just before?",
      placeholder: "A bug, an idea, anything. What happened?",
      screenshotLabel: "Include a screenshot of the game",
    },
  });
  keepKeysFromGame();
  Vaka.onUnhandledError(promptAfterCrash);
}

/** Whether feedback can be sent: false on localhost, or when the SDK could not start. */
export function feedbackAvailable(): boolean {
  return Vaka.isActive();
}

/**
 * Lets the feedback screenshot include the world. A WebGL canvas keeps its picture only until the
 * frame is shown, so the game draws once more just before the page is captured. Returns a function
 * that stops it.
 */
export function setRedraw(draw: () => void): () => void {
  redraw = draw;
  return () => {
    if (redraw === draw) redraw = null;
  };
}

/** Opens the feedback dialog with a screenshot of the game as it is now. */
export function openFeedback(options: { eventId?: string; crash?: boolean } = {}): void {
  if (!Vaka.isActive()) return;
  // The mouse is needed for the dialog.
  if (document.pointerLockElement) document.exitPointerLock();
  try {
    redraw?.();
  } catch {
    // A broken frame still leaves the rest of the page to capture.
  }
  // The capture starts before this returns, while the frame just drawn is still there.
  void showFeedback(options);
}

/** A custom analytics event. */
export function track(name: string, props?: Record<string, string | number | boolean>): void {
  Vaka.track(name, props);
}

/** A tag on everything sent from now on, such as the class being played. */
export function setTag(key: string, value: string): void {
  Vaka.setTag(key, value);
}

/** Reports an error the game caught and carried on from. */
export function captureError(error: unknown, area: string): void {
  Vaka.captureError(error, { tags: { area } });
}

/** After an uncaught error, asks the player what happened, at most once in a while. */
function promptAfterCrash(eventId: string): void {
  const now = Date.now();
  if (now - lastCrashPrompt < CRASH_PROMPT_GAP_MS) return;
  lastCrashPrompt = now;
  setTimeout(() => openFeedback({ eventId, crash: true }), 600);
}

/**
 * Typing in the dialog must not move the hero or open the game's menus: the game listens for keys
 * on the window, so key presses stop at the dialog.
 */
function keepKeysFromGame(): void {
  const host = document.querySelector<HTMLElement>("[data-vaka-feedback]");
  if (!host) return;
  const stop = (e: Event) => e.stopPropagation();
  for (const type of ["keydown", "keyup", "keypress"]) host.addEventListener(type, stop);
}
