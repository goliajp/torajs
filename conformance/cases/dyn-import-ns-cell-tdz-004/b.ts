import * as ns from "./a.ts";

class K {}
export function probe(): string {
  try {
    return "read " + ns.x;
  } catch (e: any) {
    return e.name;
  }
}
export const y = (() => {
  try {
    return "read " + ns.x;
  } catch (e: any) {
    return e.name;
  }
})();
export const k = new K() instanceof K;
