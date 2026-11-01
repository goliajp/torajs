// Types named only through a package's "exports" "types" conditions:
// the root ("./types/index.d.ts") and a "./feat/*" pattern. Each type
// annotates a value the declared function returns; tsc accepts the
// program.
import type { Count } from "pkg";
import type { Pair } from "pkg/feat/pair";
import { count } from "pkg";
import { pair } from "pkg/feat/pair";

const n: Count = count(41);
const p: Pair = pair(2, 3);
console.log(n, p.a * p.b);
