import { log } from "./log.ts";
import defer * as b from "./b.ts";
import defer * as c from "./c.ts";

function read(f: () => unknown): string {
  try {
    return String(f());
  } catch (e) {
    return e instanceof TypeError ? "TypeError" : "other";
  }
}

log.push("a " + read(() => b.x) + " " + read(() => c.x()));

export const ax = 1;

export function later(): string {
  return read(() => b.x);
}
