import * as THREE from "three";
import type { Appearance } from "../protocol/Appearance";
import type { EntityView, ViewFactory } from "../render/entityView";

export interface Preview {
  show(appearance: Appearance): void;
  dispose(): void;
}

/** A small turntable showing the character being created. */
export function createPreview(canvas: HTMLCanvasElement, factory: ViewFactory): Preview {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  renderer.setSize(canvas.clientWidth, canvas.clientHeight, false);

  const scene = new THREE.Scene();
  scene.add(new THREE.HemisphereLight(0xffffff, 0x8a7a5a, 1.3));
  const key = new THREE.DirectionalLight(0xfff2cc, 1.5);
  key.position.set(3, 5, 4);
  scene.add(key);

  const camera = new THREE.PerspectiveCamera(32, canvas.clientWidth / canvas.clientHeight, 0.1, 50);
  camera.position.set(0, 1.9, 6.2);
  camera.lookAt(0, 1.25, 0);

  let view: EntityView | null = null;
  let angle = 0.4;
  let stopped = false;
  let last = performance.now();

  const frame = (now: number) => {
    if (stopped) return;
    requestAnimationFrame(frame);
    const dt = (now - last) / 1000;
    last = now;
    if (view) {
      angle += dt * 0.6;
      view.object.rotation.y = angle;
      view.update(dt);
    }
    renderer.render(scene, camera);
  };
  requestAnimationFrame(frame);

  return {
    show: (appearance) => {
      if (view) scene.remove(view.object);
      view = factory(appearance);
      scene.add(view.object);
    },
    dispose: () => {
      stopped = true;
      renderer.dispose();
    },
  };
}
