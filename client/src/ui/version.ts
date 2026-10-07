declare const __APP_VERSION__: string;

/** The build the player is running: its commit and when it was built, stamped in by Vite. */
export const VERSION = `Version ${__APP_VERSION__}`;

/** A small line naming the build, for the foot of a menu or panel. */
export function versionTag(): HTMLElement {
  const tag = document.createElement("p");
  tag.className = "version";
  tag.textContent = VERSION;
  return tag;
}
