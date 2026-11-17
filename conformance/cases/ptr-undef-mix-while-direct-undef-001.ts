// A parameter or binding whose slot holds the undefined cell reads as
// undefined: ToBoolean(undefined) is false and `?.` short-circuits on it.

function show(r) { console.log(String(r), typeof r); }
function f(e) { let n = 0; while (e) { n++; break; } return n; }
show(f(1));
show(f(undefined));
