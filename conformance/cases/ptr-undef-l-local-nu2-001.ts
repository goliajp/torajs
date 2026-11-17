// A parameter or binding whose slot holds the undefined cell reads as
// undefined: ToBoolean(undefined) is false and `?.` short-circuits on it.

function show(r) { console.log(String(r), typeof r); }
let x: null | undefined = null; x = undefined; show(x ? 1 : 0); show(x === undefined);
