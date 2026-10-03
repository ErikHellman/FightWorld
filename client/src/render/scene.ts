import * as THREE from "three";

const CAMERA_OFFSET = new THREE.Vector3(0, 18, 13);

export interface GameScene {
  scene: THREE.Scene;
  camera: THREE.PerspectiveCamera;
  render(): void;
  follow(x: number, z: number): void;
  dispose(): void;
}

export function createScene(canvas: HTMLCanvasElement, halfSize: number): GameScene {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));

  const scene = new THREE.Scene();
  scene.background = new THREE.Color(0x8fd3f4);
  scene.add(new THREE.HemisphereLight(0xffffff, 0x6b8f4e, 1.2));
  const sun = new THREE.DirectionalLight(0xfff2cc, 1.6);
  sun.position.set(30, 50, 20);
  scene.add(sun);

  const ground = new THREE.Mesh(
    new THREE.PlaneGeometry(halfSize * 2, halfSize * 2),
    new THREE.MeshLambertMaterial({ color: 0x7ec850 }),
  );
  ground.rotation.x = -Math.PI / 2;
  scene.add(ground);
  const grid = new THREE.GridHelper(halfSize * 2, halfSize / 2, 0x5fa83c, 0x6fb846);
  grid.position.y = 0.01;
  scene.add(grid);

  const camera = new THREE.PerspectiveCamera(40, 1, 0.5, 400);

  const resize = () => {
    renderer.setSize(window.innerWidth, window.innerHeight, false);
    camera.aspect = window.innerWidth / window.innerHeight;
    camera.updateProjectionMatrix();
  };
  window.addEventListener("resize", resize);
  resize();

  return {
    scene,
    camera,
    render: () => renderer.render(scene, camera),
    follow: (x, z) => {
      camera.position.set(x + CAMERA_OFFSET.x, CAMERA_OFFSET.y, z + CAMERA_OFFSET.z);
      camera.lookAt(x, 1, z);
    },
    dispose: () => {
      window.removeEventListener("resize", resize);
      renderer.dispose();
    },
  };
}
