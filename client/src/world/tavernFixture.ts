import type { TavernData } from "../protocol/TavernData";

/** For tests: the same numbers as TAVERN in crates/game/src/tavern.rs. */
export const TAVERN: TavernData = {
  x: 0,
  z: 1000,
  half_width: 10,
  half_depth: 8,
  wall: 0.5,
  entrance: { x: -1.1, z: -21.1, radius: 1.2, to_x: 0, to_z: 995.5, to_facing: 0 },
  exit: { x: 0, z: 993.2, radius: 1.2, to_x: -1.1, to_z: -18, to_facing: 0 },
  innkeeper_x: -2,
  innkeeper_z: 1006.3,
  innkeeper_facing: Math.PI,
};
