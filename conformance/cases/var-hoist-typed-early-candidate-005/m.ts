// §16.2.1.6.4, §10.4.6.8 — a module only import() reaches: string and
// object vars that `??=`, a for-of head, a compound assignment, an
// update and destructuring in a function body store to, read through
// the namespace
export var s: string = "a";
export var t: string | undefined;
export var u: string = "u";
export var o: { n: number } = { n: 1 };
export var p: { n: number } | undefined;
export var q: { n: number } = { n: 0 };
export var k: number = 1;
t ??= "c";
p ??= { n: 3 };
for (u of ["x", "y"]) {
}
for (q of [{ n: 4 }, { n: 5 }]) {
}
k++;
s += "!";
export function put(): void {
  s = "d";
  ({ o } = { o: { n: 6 } });
  [t] = ["e"];
  k++;
}
console.log("m", s, t, u, o.n, p && p.n, q.n, k);
