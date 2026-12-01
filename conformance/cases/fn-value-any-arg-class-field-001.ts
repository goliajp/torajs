// An `any` argument for a class-typed parameter of a function value held
// in a field: an instance runs the typed body, a plain object the
// all-`any` body.
class K { constructor(public n: number) {} get2() { return this.n * 2; } }
type Op = (k: K) => number;
const one: number = JSON.parse("1");
const impl: Op = (k: K) => k.n + k.get2();
function opTop(k: K) { return k.n * 100; }
function user(o: { op: Op }, v: any) { return o.op(v); }
console.log(user({ op: impl }, new K(one)));
console.log(user({ op: impl }, { n: 5, get2: () => 41 }));
console.log(opTop(new K(2)));
