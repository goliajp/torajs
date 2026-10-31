// Two modules each `import * as foo` the same module and re-export it as
// `foo`; `export *` of both gives one unambiguous `foo`, which the entry
// imports back from itself (test262 namespace-unambiguous-if-import-star-
// as-and-export).
export * from "./ns1.ts";
export * from "./ns2.ts";
import { foo } from "./main.ts";

console.log(typeof foo);
