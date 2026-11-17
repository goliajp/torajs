// A parameter or binding whose slot holds the undefined cell reads as
// undefined: ToBoolean(undefined) is false and `?.` short-circuits on it.

function f(e) { return e ? 1 : 0 }
console.log(f(undefined))
