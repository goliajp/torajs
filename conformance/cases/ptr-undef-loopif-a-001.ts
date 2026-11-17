// A parameter or binding whose slot holds the undefined cell reads as
// undefined: ToBoolean(undefined) is false and `?.` short-circuits on it.

function show(r) { console.log(String(r), typeof r); }
function g(a = 7) { return a; }
function h(e) { return e ? 1 : 0; }
function f(e: null | undefined) { let c = 0; for (let i = 0; i < 3; i++) { if (e) c++; } return c; }
show(f(undefined));
