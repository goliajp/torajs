// a `type` alias's default stands in for an omitted argument, and the
// reference types as the default: `b.v + 1` is numeric addition
type Box<T = number> = { v: T };
const b: Box = { v: 1 };
console.log(b.v + 1);
const s: Box<string> = { v: "a" };
console.log(s.v + 1);

// a later default names an earlier parameter
type Pair<K, V = K[]> = { k: K; v: V };
const p: Pair<number> = { k: 2, v: [3, 4] };
console.log(p.k + p.v.length, p.v[1] * 2);

// a default inside another reference, and in an array
const nested: Box<Box> = { v: { v: 5 } };
console.log(nested.v.v + 1);
const list: Box[] = [{ v: 1 }, { v: 2 }];
let sum = 0;
for (const e of list) sum += e.v;
console.log(sum);

// a non-object alias with a default
type Maybe<T = string> = T | null;
const m: Maybe = "x";
console.log(m === null ? "none" : m.length);
