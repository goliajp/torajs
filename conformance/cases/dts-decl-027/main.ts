// A program with an import(): the package's declared type and call
// reach the static import, and the dynamically imported module, which
// imports the package as well, runs at its import.
import type { T } from "pkg";
import { f } from "pkg";

const a: T = f(1);
console.log("before", a);
const m = await import("./later.ts");
console.log("after", m.later());
