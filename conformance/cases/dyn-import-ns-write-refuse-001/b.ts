import * as ns from "./a.ts";

class K {}
export function poke(): string {
  const out: string[] = [];
  try {
    ns.x = 9;
    out.push("set");
  } catch (e: any) {
    out.push(e.name);
  }
  try {
    delete ns.x;
    out.push("deleted");
  } catch (e: any) {
    out.push(e.name);
  }
  out.push(String(ns.x));
  return out.join(" ");
}
export const k = new K() instanceof K;
