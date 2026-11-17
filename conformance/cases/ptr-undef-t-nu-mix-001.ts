// A parameter or binding whose slot holds the undefined cell reads as
// undefined: ToBoolean(undefined) is false and `?.` short-circuits on it.

function show(r) { console.log(String(r), typeof r); }
function f(e: null | undefined) { return e ? 1 : 0; }
show(f(null)); show(f(undefined));
