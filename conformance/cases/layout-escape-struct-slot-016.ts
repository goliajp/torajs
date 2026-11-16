// A nullable class field taking `null` through an `any` field, with no
// other object behind the class anywhere in the program.
class K {
  k = 1;
}
const u: { b: any } = { b: null };
const w: { b: K | null } = u;
console.log(w.b, w.b === null);
const v: { b: any } = { b: new K() };
const t: { b: K | null } = v;
console.log(t.b?.k, t.b === v.b, t.b instanceof K);
