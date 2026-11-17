// A parameter or binding whose slot holds the undefined cell reads as
// undefined: ToBoolean(undefined) is false and `?.` short-circuits on it.

function show(r) { console.log(String(r), typeof r); }
async function f(e) { const v = await e; if (v && 1) return "t"; return "f"; }
f(undefined).then(show);
