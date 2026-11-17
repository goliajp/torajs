// A pointer slot holding the undefined cell converts to "undefined" in a
// string concatenation and compares as undefined against an any value.

function show(r) { console.log(String(r), typeof r); }
function g(a = 7) { return a; }
function h(e) { return e ? 1 : 0; }
function f(e: null | undefined) { return "s" + e; }
show(f(undefined));
