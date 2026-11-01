import type { Scaled } from "./src/lib.js";
import { scale } from "#src/lib";

export function scaled(x: number): Scaled {
  return { by: 10, value: scale(x) };
}
