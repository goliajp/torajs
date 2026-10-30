// §10.1.8.1 OrdinaryGet — a class accessor found on a struct further
// up the receiver's chain runs its getter with the ORIGINAL receiver
// as `this` (it used to read undefined)
class C {
  a: number = 1;
  get g(): number { return this.a + 10; }
}
const p = new C();
const o: any = Object.create(p);
console.log(o.g);
o.a = 5;
console.log(o.g, p.g);
console.log("g" in o, o.hasOwnProperty("g"));
// two links up, typed and any bindings alike
const deep: any = Object.create(Object.create(new C()));
deep.a = 7;
console.log(deep.g);
const typed = Object.create(new C()) as C;
console.log(typed.g);
// the getter's `this` is the receiver itself
class S { get self(): any { return this; } }
const so: any = Object.create(new S());
console.log(so.self === so);
// an own data property one link down shadows the accessor
const mid: any = Object.create(new C());
Object.defineProperty(mid, "g", { value: 5, writable: true, configurable: true });
console.log(Object.create(mid).g);
// a set-only accessor reads undefined; a throwing getter propagates
class W { set only(v: number) {} }
console.log((Object.create(new W()) as any).only);
class E { get boom(): number { throw new RangeError("boom"); } }
try { console.log((Object.create(new E()) as any).boom); } catch (e) { console.log("caught", e instanceof RangeError); }
// a re-parented struct inherits from a struct prototype the same way
class X { z: number = 0; }
const x: any = new X();
Object.setPrototypeOf(x, new C());
console.log(x.g);
// a setPrototypeOf'd literal
const lit: any = { a: 30 };
Object.setPrototypeOf(lit, new C());
console.log(lit.g);
