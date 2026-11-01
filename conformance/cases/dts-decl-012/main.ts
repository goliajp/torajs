// A package's main entry imported by its path, "pkg/dist/index.js":
// tsc reads @types/pkg/dist/index.d.ts (x: number), not the
// @types/pkg/index.d.ts (x: string) that "pkg" reads, and accepts the
// program.
import { f } from "pkg/dist/index.js";

console.log(f(1));
