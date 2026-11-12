// A dynamic function body that reads its own `this` and holds nested
// functions with theirs: only the own reads take the call's receiver
// (§10.2.1.2); each nested function binds its own.
const o: any = { tag: "o" };
const r: any = Function("function f(){}; return this").call(o);
console.log(r === o);
const pair: any = Function(
  "function g(){ return this.tag }; var h = function(){ return this }; return [this.tag, g.call({ tag: 'g' }), h.call(this) === this]",
).call(o);
console.log(pair[0], pair[1], pair[2]);
const m: any = Function("var self = this; return { who() { return this === self } }").call(o);
console.log(m.who(), m.who.call(o));
const free: any = Function("function f(){ return 1 }; return this === globalThis")();
console.log(free);
console.log("done");
