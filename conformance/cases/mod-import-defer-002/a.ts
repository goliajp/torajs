import { log } from "./log.ts";
import "./b.ts";
import defer * as inner from "./inner.ts";

log.push("a");

export const value = 20;

export function twice(): number {
  return value * 2;
}

export function readInner(): number {
  return inner.n;
}
