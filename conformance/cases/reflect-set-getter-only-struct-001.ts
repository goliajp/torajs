// §28.1.13 Reflect.set answers false for a getter-only accessor of a
// typed object literal or class instance; it never throws (the
// refusal is §10.1.9.2 step 3's false). Strict assignment still does.
const o = { get p() { return "a"; }, set q(v: string) { console.log("set", v); } };
console.log(Reflect.set(o, "p", "b"), o.p);
console.log(Reflect.set(o, "q", "z"));
class C { get g(): number { return 1; } }
const c = new C();
console.log(Reflect.set(c, "g", 2), c.g);
const a: any = c;
try { a.g = 3; console.log("no throw"); } catch (e) { console.log(e instanceof TypeError); }
