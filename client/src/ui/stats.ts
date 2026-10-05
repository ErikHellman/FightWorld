/** A corner readout of frame times and draw counts, for playtests (`?stats`). */
export function createStatsOverlay(root: HTMLElement): { show(text: string): void; dispose(): void } {
  const el = document.createElement("div");
  el.className = "hud-stats";
  root.append(el);
  return {
    show: (text) => {
      el.textContent = text;
    },
    dispose: () => el.remove(),
  };
}
