import { log } from "./log.ts";

export function getW(): number {
  return w;
}

log.push("x");

export let w = 1;
w = w + 1;
