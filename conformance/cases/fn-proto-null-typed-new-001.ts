// §10.1.14 GetPrototypeFromConstructor: a function whose prototype is null
// constructs instances that inherit from %Object.prototype%
function F(this: any) { this.a = 1; }
(F as any).prototype = null;
const o: any = new (F as any)();
console.log(Object.getPrototypeOf(o) === Object.prototype, o instanceof Object, o.a, typeof o.toString);
function G(this: any, n: number) { this.n = n; }
G.prototype = null as any;
const p: any = new (G as any)(2);
console.log(Object.getPrototypeOf(p) === Object.prototype, p.n);
try { console.log(p instanceof (G as any)); } catch (e: any) { console.log(e.constructor.name); }
class K {}
const H: any = function () {};
H.prototype = null;
const q = new H();
console.log(Object.getPrototypeOf(q) === Object.prototype, q instanceof K);
function U(this: any, undefined: any) { this.u = 1; }
(U as any).prototype = null;
const u: any = new (U as any)({ k: 1 });
console.log(Object.getPrototypeOf(u) === Object.prototype, u.k, u.u);
