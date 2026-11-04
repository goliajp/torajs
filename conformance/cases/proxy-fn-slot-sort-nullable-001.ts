// A comparator read out of a function slot that took an `any` value
// sorts an array whose elements may be null: null is handed to the
// comparator like any other value (§23.1.3.30.2 sets aside undefined
// only), so it lands where the comparator puts it.
class Item {
  constructor(public n: number) {}
}
type C = (a: Item | null, b: Item | null) => number;
type S = (a: string | null, b: string | null) => number;
const cs: C[] = [(a: Item | null, b: Item | null) => 0];
const ss: S[] = [(a: string | null, b: string | null) => 0];
cs[0] = new Proxy(
  (a: Item | null, b: Item | null) => (a === null ? -1 : b === null ? 1 : a.n - b.n),
  {},
) as any;
ss[0] = ((a: string | null, b: string | null) =>
  a === null ? -1 : b === null ? 1 : a < b ? -1 : a > b ? 1 : 0) as any;
const xs: (Item | null)[] = [];
for (let i = 0; i < 6; i++) xs.push(i % 3 === 1 ? null : new Item((i * 5) % 7));
xs.sort(cs[0]);
console.log("items", xs.map((x) => (x === null ? "null" : String(x.n))).join());
const strs: (string | null)[] = [];
for (const s of ["b", "", "c", "a", ""]) strs.push(s === "" ? null : s);
strs.sort(ss[0]);
console.log("strs", JSON.stringify(strs));
const plain: Item[] = [];
for (let i = 0; i < 4; i++) plain.push(new Item((i * 3) % 5));
plain.sort(cs[0]);
console.log("plain", plain.map((x) => x.n).join());
