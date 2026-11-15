// An object type whose field is a class takes an object whose field is
// `any`, the field written nullable, optional, or through an alias or
// an interface: the field holds whatever the source's holds, an object
// of another class or `null` included, read by name.
class K {
  k = 1;
}
class L {
  z = 0;
  k = 5;
}
const g: { b: any } = { b: new L() };
const r: { b: K | null } = g;
console.log(r.b === g.b, r.b?.k);
type P = { b: K };
const s: P = g;
console.log(s.b.k, s.b === g.b);
interface I {
  b: K;
}
const i: I = g;
console.log(i.b.k, i.b === g.b);
const o: { b?: K } = g;
console.log(o.b?.k, o.b === g.b);
const u: { b: any } = { b: null };
const w: { b: K | null } = u;
console.log(w.b);
const x: { b: any } = { b: undefined };
const y: { b?: K } = x;
console.log(y.b);
