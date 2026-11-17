// A parameter or binding whose slot holds the undefined cell reads as
// undefined: ToBoolean(undefined) is false and `?.` short-circuits on it.

function show(r) { console.log(String(r), typeof r); }
function f(x, e) { return e ? 1 : 0; }
show(f(1, 1));
show(f(1, undefined));
