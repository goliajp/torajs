import * as ns from "./a.ts";
export function peek(): string {
  let r: string;
  try {
    r = String(ns.a);
  } catch (e) {
    r = (e as Error).name;
  }
  return r + " " + String(ns.s) + " " + typeof ns.s;
}
