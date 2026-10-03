import * as THREE from "three";
import type { PropLibrary } from "../render/props";

export interface ItemIcons {
  /** A picture of the asset manifest model `model`, as an image URL; undefined when there is no such model. */
  icon(model: string): string | undefined;
  dispose(): void;
}

/** Icons are drawn at this many pixels square, enough for a cell on a dense screen. */
const SIZE = 128;
/** Half the height of the view; a model is scaled so its longest side is 1. */
const VIEW = 0.6;

/** Draws each item's own model once, so the bags show what lies on the ground and sits in the hand. */
export function createItemIcons(props: PropLibrary): ItemIcons {
  const cache = new Map<string, string>();
  let renderer: THREE.WebGLRenderer | null = null;

  const scene = new THREE.Scene();
  scene.add(new THREE.HemisphereLight(0xffffff, 0x8a7a5a, 1.5));
  const key = new THREE.DirectionalLight(0xfff2cc, 1.6);
  key.position.set(3, 5, 4);
  scene.add(key);
  const camera = new THREE.OrthographicCamera(-VIEW, VIEW, VIEW, -VIEW, 0.1, 10);
  camera.position.set(1.2, 1.1, 2.4);
  camera.lookAt(0, 0, 0);

  const draw = (template: THREE.Object3D): string => {
    if (!renderer) {
      renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
      renderer.setSize(SIZE, SIZE, false);
    }
    const copy = template.clone();
    const box = new THREE.Box3().setFromObject(copy);
    const size = box.getSize(new THREE.Vector3());
    copy.position.sub(box.getCenter(new THREE.Vector3()));
    const holder = new THREE.Group();
    holder.add(copy);
    holder.scale.setScalar(1 / Math.max(0.01, size.x, size.y, size.z));
    // Swords and staves are tall and thin; lean them so they fill the square.
    if (size.y > 2 * Math.max(size.x, size.z)) holder.rotation.z = -0.6;
    scene.add(holder);
    renderer.render(scene, camera);
    scene.remove(holder);
    return renderer.domElement.toDataURL();
  };

  return {
    icon: (model) => {
      const known = cache.get(model);
      if (known) return known;
      const template = props.get(model);
      if (!template) return undefined;
      const url = draw(template);
      cache.set(model, url);
      return url;
    },
    dispose: () => {
      renderer?.dispose();
      renderer = null;
    },
  };
}
