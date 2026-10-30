// `==` / `!=` between two function values (§7.2.14): identity, as
// `===`, plus null == undefined when either side is a nullable slot.
function f(): number { return 1; }
function g(): number { return 2; }
console.log(f == f, f == g, f != g, f != f);

const a = () => 3;
const b = a;
const c = () => 3;
console.log(a == b, a == c, b != c, a != a);

let u: (() => number) | undefined = undefined;
let n: (() => number) | null = null;
console.log(u == null, n == undefined, u == undefined, n == null);
console.log(u != null, n != undefined);
console.log(u == n, u != n, n == u);
console.log(u == a, n != c);

u = f;
console.log(u == null, u == f, u == g, u != undefined);
u = a;
n = a;
console.log(u == n, u != n, u == c, n == b);

let m: (() => number) | null = f;
console.log(m == f, f == m, m != f, m == a);

const fs: Array<() => number> = [a, c, f];
console.log(fs[0] == a, fs[1] == a, fs[2] == f, fs[2] != g);
