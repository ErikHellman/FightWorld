import * as THREE from "three";

// Shared by every fading material: a hole in screen space around the player,
// cut only into surfaces that are nearer to the camera than the player is.
const uniforms = {
  uFadeCenter: { value: new THREE.Vector2() },
  uFadeRadius: { value: 0 },
  uFadeDepth: { value: 0 },
};

const MAIN = "void main() {";
const FADE_MAIN = `
uniform vec2 uFadeCenter;
uniform float uFadeRadius;
uniform float uFadeDepth;
void main() {
  if (vViewPosition.z < uFadeDepth) {
    float d = distance(gl_FragCoord.xy, uFadeCenter) / uFadeRadius;
    if (d < 1.0) {
      float keep = mix(0.12, 1.0, smoothstep(0.55, 1.0, d));
      vec2 cell = floor(gl_FragCoord.xy);
      float dither = fract(52.9829189 * fract(dot(cell, vec2(0.06711056, 0.00583715))));
      if (dither > keep) discard;
    }
  }
`;

/** A copy of a lit material that dithers away when it hides the player. */
export function withFade<T extends THREE.Material>(material: T): T {
  const faded = material.clone();
  faded.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms);
    shader.fragmentShader = shader.fragmentShader.replace(MAIN, FADE_MAIN);
  };
  faded.customProgramCacheKey = () => "fightworld-fade";
  return faded as T;
}

const scratch = new THREE.Vector3();

/** Call once per frame after the camera has moved. `bufferSize` is the drawing buffer in pixels. */
export function updateFade(camera: THREE.Camera, bufferSize: THREE.Vector2, player: THREE.Vector3): void {
  scratch.copy(player).applyMatrix4(camera.matrixWorldInverse);
  uniforms.uFadeDepth.value = -scratch.z - 2.5;
  scratch.copy(player).project(camera);
  uniforms.uFadeCenter.value.set(((scratch.x + 1) / 2) * bufferSize.x, ((scratch.y + 1) / 2) * bufferSize.y);
  uniforms.uFadeRadius.value = bufferSize.y * 0.12;
}
