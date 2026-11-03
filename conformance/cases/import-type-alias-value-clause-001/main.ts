// a value import clause may name a type under an alias
import { T as U, Box as B, Pt as P, k } from "./t";
const u: U = { n: k };
const b: B<number> = { v: u.n + 1 };
const p: P = { x: b.v * 2 };
console.log(u.n, b.v, p.x);
