// The assertion keeps the caught array's identity under a conditional,
// `&&` and `||`, in an array destructuring assignment, and when the
// declared type is `ReadonlyArray<T>`, `Array<T>`, an alias or an
// object element type.
type Nums = number[];
const xs = [10, 20, 30];
const on = xs.length > 0;

let a: number[] = [];
try { throw xs; } catch (e) { a = on ? (e as number[]) : []; }
a.push(1);
console.log(xs.length, a === xs);

let b: number[] = [];
try { throw xs; } catch (e) { b = on && (e as number[]); }
b.push(2);
console.log(xs.length, b === xs);

let c: number[] = [];
try { throw xs; } catch (e) { c = (e as number[]) || []; }
c.push(3);
console.log(xs.length, c === xs);

let d: number[] = [];
try { throw xs; } catch (e) { [d] = [e as number[]]; }
d.push(4);
console.log(xs.length, d === xs);

const ro = [1, 2];
try { throw ro; } catch (e) {
  const r: ReadonlyArray<number> = e as ReadonlyArray<number>;
  console.log(r === ro, r.length);
}

try { throw xs; } catch (e) {
  const g: Array<number> = e as Array<number>;
  g.push(5);
  const h: Nums = e as Nums;
  h.push(6);
  console.log(xs.length, g === xs, h === xs);
}

const objs = [{ v: 1 }, { v: 2 }];
try { throw objs; } catch (e) {
  const os: { v: number }[] = e as { v: number }[];
  os.push({ v: 3 });
  console.log(objs.length, os === objs, objs[2].v);
}
