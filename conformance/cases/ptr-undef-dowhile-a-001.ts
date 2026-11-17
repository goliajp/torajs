// A parameter or binding whose slot holds the undefined cell reads as
// undefined: ToBoolean(undefined) is false and `?.` short-circuits on it.

function show(r) { console.log(String(r), typeof r); }
function g(a = 7) { return a; }
function h(e) { return e ? 1 : 0; }
function f(e: null | undefined) { let n = 0; do { n++; } while (e && n < 3); return n; }
show(f(undefined));
