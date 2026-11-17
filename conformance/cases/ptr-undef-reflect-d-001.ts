// A pointer slot holding the undefined cell crosses into the dynamic
// runtime as undefined, so `in`, Object.keys / hasOwn and any[] see undefined.

function show(r) { console.log(String(r), typeof r); }
function f(e: undefined) { try { return Reflect.has(e, "x"); } catch (err) { return "TE"; } }
show(f(undefined));
