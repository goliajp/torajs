import * as b from "./m.ts";
export const seen = Object.keys(b).join(",") + ":" + b.v;
export function same(x: object): boolean {
  return x === b;
}
