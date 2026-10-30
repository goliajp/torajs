// a fn value that may be null crosses a generic parameter
function inc(n: number): number { return n + 1; }
function dbl(n: number): number { return n * 2; }
function id<T>(x: T): T { return x; }
function pair<T>(a: T, b: T): T[] { return [a, b]; }
function run(b: boolean) {
  console.log(id(b ? inc : null)?.(41));
  const d = id(b ? dbl : null);
  console.log(d === null, d?.(21));
  const c = b ? inc : null;
  console.log(id(c)?.(1), id(c) === c);
  const ps = pair(b ? inc : null, dbl);
  console.log(ps.length, ps[1](5), ps[0] === null);
}
run(true);
run(false);
