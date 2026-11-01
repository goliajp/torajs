import { twice, type Pair } from "./lib.js";

export function pair(): Pair {
  return { left: twice(2), right: twice(3) };
}
