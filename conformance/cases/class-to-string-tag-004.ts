// a subclass of a builtin with a tag answers the builtin's tag from
// `x.toString()` (§20.1.3.6 step 15: Map.prototype, Promise.prototype
// and %TypedArray%.prototype each give `@@toStringTag`)
class M extends Map<string, number> {}
class P extends Promise<number> {}
class U extends Uint8Array {}
const m = new M();
const p = new P((r) => r(1));
const u = new U(2);
console.log(m.toString(), p.toString(), u.toString());
console.log(Object.prototype.toString.call(m), Object.prototype.toString.call(u));
