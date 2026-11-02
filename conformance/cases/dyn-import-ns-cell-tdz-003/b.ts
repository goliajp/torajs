import * as ns from "./a.ts";

class K {}
export const y = "z" in ns && !("w" in ns) ? 2 : 0;
export const k = new K() instanceof K;
