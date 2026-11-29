// a function argument of another face handed to a value that holds a
// bare function pointer: the call reaches the declaration through its
// fn object

type Op = (n: number, f: (x: number) => number) => number;

function ap(n: number, f: (x: number) => number): number {
  return f(n) + f(n + 1);
}

function bp(n: number, f: (x: number) => number): number {
  return f(n) * 2;
}

function hs(n: number, f: (x: number) => string): string {
  return f(n) + "|" + f(n + 1);
}

function vs(n: number, f: (x: number) => void): void {
  f(n);
}

let g = ap;
console.log(g(1, (x) => x + 1));

let t: Op = ap;
console.log(t(1, (x) => x + 1));

let h = ap;
if (process.argv.length > 99) h = bp;
console.log(h(1, (x) => x + 1));

function inner() {
  let k = ap;
  return k(2, (x) => x * 2);
}
console.log(inner());

const c = process.argv.length > 99;
console.log((c ? ap : bp)(1, (x) => x + 1));

let o: Op | undefined = ap;
console.log(o?.(1, (x) => x + 1));

function run(op: Op) {
  const q = op;
  return q(1, (x) => x + 1);
}
console.log(run(ap));

let s = hs;
console.log(s(1, (x) => "v" + x));

let v = vs;
v(1, (x) => console.log("got", x, typeof x));
