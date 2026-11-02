// a namespace member read is the export's binding, wherever it is
// read: a frame that declares a name spelled like the export (a const,
// a parameter, a catch parameter, an arrow parameter, a loop binding,
// a nested function, a block at the top level) still reads the export
// through `ns.x`, never its own `x`
import * as ns from "./a.ts";

function g1() { const x = 5; return ns.x; }
function g2(x: number) { return ns.x + x * 0; }
function g3() { try { throw 7; } catch (x) { return ns.x; } }
const g4 = (x: number) => ns.x + x * 0;
function g5() { let r = 0; for (const x of [9]) { r = ns.x + x * 0; } return r; }
function g6() { function x() { return 4; } return ns.x + x() * 0; }
function plain() { return ns.x; }
let top = 0;
{
  const x = 3;
  top = ns.x + x * 0;
}
console.log(g1(), g2(6), g3(), g4(8), g5(), g6(), plain(), top);
ns.bump();
console.log(g1(), g2(6), g3(), g4(8), g5(), g6(), plain());
