import type { CryptData } from "../protocol/CryptData";

/** For tests: the same numbers as CRYPT in crates/game/src/crypt.rs. */
export const CRYPT: CryptData = {
  x: 2000,
  z: 0,
  spacing: 200,
  columns: 4,
  rooms: 8,
  half_width: 10,
  half_depth: 14,
  wall: 0.5,
  entrance: { x: 105, z: -109.2, radius: 1.2, to_x: 105, to_z: -106, to_facing: 0 },
  exit: { x: 2000, z: -12.8, radius: 1.2, to_x: 105, to_z: -106, to_facing: 0 },
};
