// A pointer slot holding the undefined cell crosses into the dynamic
// runtime as undefined, so `in`, Object.keys / hasOwn and any[] see undefined.

function show(r) { console.log(String(r), typeof r); }
function f(e: undefined) { const k = "x"; try { return k in e; } catch (err) { return "TE"; } }
show(f(undefined));
