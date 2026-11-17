// A pointer slot holding the undefined cell crosses into the dynamic
// runtime as undefined, so `in`, Object.keys / hasOwn and any[] see undefined.
// exit-code: 1

function f(e: undefined) { return Object.keys(e).length; }
console.log("before");
console.log(f(undefined));
