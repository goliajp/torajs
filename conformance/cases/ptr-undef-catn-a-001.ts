// A pointer slot holding the undefined cell converts to "undefined" in a
// string concatenation and compares as undefined against an any value.

function show(r) { console.log(String(r), typeof r); }
function f(e: null | undefined) { return "s" + e + 1; }
show(f(undefined));
