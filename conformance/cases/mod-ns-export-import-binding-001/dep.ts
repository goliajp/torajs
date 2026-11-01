import { log } from "./log.ts";
log.push("dep");
export const foo = 1;
export function twice(n: number): number {
  return n * 2;
}
