// An object type whose field is a class takes an object whose field is
// `any`: the field holds whatever the source's holds, read by name.
class K {
  k = 1;
}
const h: { b: any } = JSON.parse('{"b":5}');
const q: { b: K } = h;
console.log(typeof q.b);
const g: { b: any } = { b: { k: 2 } };
const r: { b: K } = g;
console.log(r.b.k, r.b instanceof K, r.b === g.b);
const s: { b: any } = { b: new K() };
const t: { b: K } = s;
console.log(t.b.k, t.b instanceof K, new K().k);
