import * as THREE from "three";

export type TextureId = "glow" | "puff" | "spark" | "star" | "ring" | "shield" | "petal" | "flake" | "beam";

const SIZE = 64;
const made = new Map<TextureId, THREE.Texture>();

function radial(g: CanvasRenderingContext2D, s: number, stops: [number, string][]): void {
  const gradient = g.createRadialGradient(s / 2, s / 2, 0, s / 2, s / 2, s / 2);
  for (const [at, color] of stops) gradient.addColorStop(at, color);
  g.fillStyle = gradient;
  g.fillRect(0, 0, s, s);
}

/** White shapes; a material's colour tints them. */
const DRAW: Record<TextureId, (g: CanvasRenderingContext2D, s: number) => void> = {
  glow: (g, s) => radial(g, s, [[0, "rgba(255,255,255,1)"], [0.35, "rgba(255,255,255,0.6)"], [1, "rgba(255,255,255,0)"]]),
  puff: (g, s) => radial(g, s, [[0, "rgba(255,255,255,0.9)"], [0.6, "rgba(255,255,255,0.35)"], [1, "rgba(255,255,255,0)"]]),
  spark: (g, s) => {
    radial(g, s, [[0, "rgba(255,255,255,1)"], [0.2, "rgba(255,255,255,0.4)"], [0.5, "rgba(255,255,255,0)"]]);
    g.fillStyle = "white";
    g.fillRect(s / 2 - 1, 4, 2, s - 8);
    g.fillRect(4, s / 2 - 1, s - 8, 2);
  },
  star: (g, s) => {
    g.fillStyle = "white";
    g.beginPath();
    for (let i = 0; i < 10; i++) {
      const r = (i % 2 === 0 ? 0.45 : 0.2) * s;
      const a = (i * Math.PI) / 5 - Math.PI / 2;
      g.lineTo(s / 2 + Math.cos(a) * r, s / 2 + Math.sin(a) * r);
    }
    g.closePath();
    g.fill();
  },
  ring: (g, s) => {
    g.strokeStyle = "white";
    g.lineWidth = s * 0.08;
    g.beginPath();
    g.arc(s / 2, s / 2, s * 0.4, 0, Math.PI * 2);
    g.stroke();
  },
  shield: (g, s) => {
    g.beginPath();
    g.moveTo(s * 0.2, s * 0.15);
    g.lineTo(s * 0.8, s * 0.15);
    g.lineTo(s * 0.8, s * 0.5);
    g.quadraticCurveTo(s * 0.8, s * 0.8, s * 0.5, s * 0.92);
    g.quadraticCurveTo(s * 0.2, s * 0.8, s * 0.2, s * 0.5);
    g.closePath();
    g.fillStyle = "rgba(255,255,255,0.35)";
    g.fill();
    g.strokeStyle = "white";
    g.lineWidth = s * 0.06;
    g.stroke();
  },
  petal: (g, s) => {
    g.fillStyle = "white";
    g.beginPath();
    g.ellipse(s / 2, s / 2, s * 0.18, s * 0.38, 0.5, 0, Math.PI * 2);
    g.fill();
  },
  flake: (g, s) => {
    g.strokeStyle = "white";
    g.lineWidth = s * 0.05;
    for (let k = 0; k < 3; k++) {
      const a = (k * Math.PI) / 3;
      g.beginPath();
      g.moveTo(s / 2 - Math.cos(a) * s * 0.4, s / 2 - Math.sin(a) * s * 0.4);
      g.lineTo(s / 2 + Math.cos(a) * s * 0.4, s / 2 + Math.sin(a) * s * 0.4);
      g.stroke();
    }
  },
  // Opaque at the bottom, clear at the top: a column of light.
  beam: (g, s) => {
    const gradient = g.createLinearGradient(0, s, 0, 0);
    gradient.addColorStop(0, "rgba(255,255,255,0.9)");
    gradient.addColorStop(1, "rgba(255,255,255,0)");
    g.fillStyle = gradient;
    g.fillRect(0, 0, s, s);
  },
};

/** A small white texture, drawn on a canvas the first time it is asked for. */
export function fxTexture(id: TextureId): THREE.Texture {
  let texture = made.get(id);
  if (!texture) {
    const canvas = document.createElement("canvas");
    canvas.width = SIZE;
    canvas.height = SIZE;
    DRAW[id](canvas.getContext("2d")!, SIZE);
    texture = new THREE.CanvasTexture(canvas);
    texture.colorSpace = THREE.SRGBColorSpace;
    made.set(id, texture);
  }
  return texture;
}
