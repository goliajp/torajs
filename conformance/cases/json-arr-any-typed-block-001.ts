// An `any[]` binding can hold a block that was born with raw number
// slots: a `map` product, a spread outside a declaration, a value
// handed back from a function. JSON.stringify must read such a block
// by the element kind on its header, not as NaN-boxed slots; indexed
// reads, sorting and the any-side walk already did.
const base: number[] = [1, 2, 3];
const holder: { f: any } = { f: null };

const n: number[] = base.map((x) => x * 1.5);
holder.f = n;
console.log(JSON.stringify(n), JSON.stringify(holder.f), n[0], n[2]);
console.log(JSON.stringify(n.slice().sort((a, b) => b - a)));

const z: number[] = base.map((x) => x - 1);
holder.f = z;
console.log(JSON.stringify(z), JSON.stringify(z, null, 1));

let s: number[] = [0];
s = [...base, 4.5];
holder.f = s;
console.log(JSON.stringify(s), JSON.stringify({ s }));

function out(): number[] {
  return base.map((x) => x / 4);
}
const r: number[] = out();
holder.f = r;
console.log(JSON.stringify([r, r]));

const lit: number[] = [0.5, 2];
holder.f = lit;
console.log(JSON.stringify(lit));
