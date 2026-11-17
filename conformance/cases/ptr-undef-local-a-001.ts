// A parameter or binding whose slot holds the undefined cell reads as
// undefined: ToBoolean(undefined) is false and `?.` short-circuits on it.

function show(r) { console.log(String(r), typeof r); }
function g(a = 7) { return a; }
function h(e) { return e ? 1 : 0; }
function f() { let e: undefined = undefined; return e ? 1 : 0; }
show(f());
function k() { let e: null | undefined = undefined; return e?.toString(); }
show(k());
function m() { let e: null | undefined = undefined; return !e; }
show(m());
