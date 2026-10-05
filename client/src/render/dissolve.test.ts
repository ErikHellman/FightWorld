import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { addDissolve } from "./dissolve";

describe("addDissolve", () => {
  it("crumbles the material by a uniform it shares, keyed so its program is reused", () => {
    const material = new THREE.MeshStandardMaterial();
    const amount = { value: 0.3 };
    addDissolve(material, amount);
    const shader = {
      uniforms: {} as Record<string, THREE.IUniform>,
      vertexShader: "#include <common>\nvoid main() {\n#include <begin_vertex>\n}",
      fragmentShader: "#include <common>\nvoid main() {\n#include <dithering_fragment>\n}",
    };
    material.onBeforeCompile(shader as unknown as THREE.WebGLProgramParametersWithUniforms, {} as THREE.WebGLRenderer);
    expect(shader.uniforms.uDissolve).toBe(amount);
    expect(shader.vertexShader).toContain("vDissolvePos = position;");
    expect(shader.fragmentShader).toContain("discard");
    expect(material.customProgramCacheKey()).toBe("dissolve");
  });
});
