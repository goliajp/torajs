// "./lib.js" beside lib.js, lib.ts and lib.d.ts: the runtime runs
// lib.js, while tsc reads lib.ts (x: number) ahead of lib.d.ts
// (x: string) and accepts the program. TypeScript source declares
// nothing this compiler takes, so the call is held to no signature.
import { f } from "./lib.js";

console.log(f(1));
