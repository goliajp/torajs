// A pointer slot holding the undefined cell crosses into the dynamic
// runtime as undefined, so `in`, Object.keys / hasOwn and any[] see undefined.

function show(r) { console.log(String(r), typeof r); }
function g(a = 7) { return a; }
function h(e) { return e ? 1 : 0; }
function f(e) { try { return "x" in e; } catch (err) { return "TE"; } }
show(f(undefined));
