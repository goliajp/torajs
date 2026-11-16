// A nested object read by name through a field of an object type keeps
// its identity, at every depth: writes through either name are seen
// through the other.
type P = { b: { k: { m: number } } };
const h: { b: any } = { b: JSON.parse('{"k":{"m":1}}') };
const q: P = h;
console.log(q.b === h.b, q.b.k === h.b.k);
q.b.k.m = 9;
console.log(h.b.k.m);
h.b.k.m = 4;
console.log(q.b.k.m);
