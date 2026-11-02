import * as a from "./a.ts";
export function peek(): string {
  const k = "n";
  const f = "flag";
  const vals = Object.values(a).map((v) => typeof v + ":" + String(v));
  return [String(a.n), String(a.flag), String(a[k]), String(a[f]), JSON.stringify(vals)].join(" ");
}
