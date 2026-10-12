/** Where (x, z) lies from the village at the world's centre, as the minimap shows it: north is -Z. */
export function compass(x: number, z: number): string {
  if (Math.hypot(x, z) < 1) return "in the village";
  const names = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];
  // Clockwise from north (-Z) toward east (+X).
  const turn = (Math.atan2(x, -z) / (Math.PI * 2) + 1) % 1;
  return `to the ${names[Math.round(turn * 8) % 8]}`;
}

/** What everyone reads when a champion arrives. */
export function championNotice(name: string, x: number, z: number): string {
  return `${name} has come, ${compass(x, z)}. It is marked on your map.`;
}
