import type * as THREE from "three";

/**
 * Makes `material` crumble away as `amount.value` goes from 0 to 1, in blocks fixed to the body
 * (its rest-pose positions), with a glowing edge. Materials sharing the key share one program.
 */
export function addDissolve(material: THREE.Material, amount: { value: number }): void {
  material.onBeforeCompile = (shader) => {
    shader.uniforms.uDissolve = amount;
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec3 vDissolvePos;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\nvDissolvePos = position;");
    shader.fragmentShader = shader.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>
uniform float uDissolve;
varying vec3 vDissolvePos;
float dissolveNoise(vec3 p) { return fract(sin(dot(floor(p * 9.0), vec3(12.9898, 78.233, 37.719))) * 43758.5453); }`,
      )
      .replace(
        "#include <dithering_fragment>",
        `#include <dithering_fragment>
float dissolveAt = dissolveNoise(vDissolvePos);
if (dissolveAt < uDissolve) discard;
if (uDissolve > 0.0 && dissolveAt < uDissolve + 0.08) gl_FragColor.rgb = mix(gl_FragColor.rgb, vec3(0.55, 1.0, 0.6), 0.8);`,
      );
  };
  material.customProgramCacheKey = () => "dissolve";
}
