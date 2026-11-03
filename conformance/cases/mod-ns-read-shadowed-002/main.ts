// b re-exports a's `x` as `y`, and the entry imports it as `q` first,
// so a's binding lands as `q` and b's `y` is a second spelling of the
// same binding. A read of `nb.y` is that binding, live, under a frame
// that declares a name spelled like either one (`q`, `y`) or like
// a's own `x`
import { x as q, bump } from "./a.ts";
import * as nb from "./b.ts";

function gx(x: number) { return nb.y + x * 0; }
function gq(q: number) { return nb.y + q * 0; }
function gy(y: number) { return nb.y + y * 0; }
function lq() { const q = 7; return nb.y + q * 0; }
function plain() { return nb.y; }
console.log(gx(0), gq(0), gy(0), lq(), plain(), q);
bump();
console.log(gx(0), gq(0), gy(0), lq(), plain(), q);
