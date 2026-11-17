// A parameter or binding whose slot holds the undefined cell reads as
// undefined: ToBoolean(undefined) is false and `?.` short-circuits on it.

function show(r) { console.log(String(r), typeof r); }
function f(e) { let c = 0; for (let i = 0; i < 1000; i++) { if (!e) c++; } return c; }
show(f(undefined));
