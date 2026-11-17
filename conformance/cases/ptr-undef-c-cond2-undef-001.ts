// A parameter or binding whose slot holds the undefined cell reads as
// undefined: ToBoolean(undefined) is false and `?.` short-circuits on it.

function show(r) { console.log(String(r), typeof r); }
function g(e) { return e ? 1 : 0; }
function h(e) { return typeof e; }
function k(e) { return e === undefined; }
let u;
function f(e) { if (!e) return "f"; return "t"; }
show(f(undefined));
