// A write through an `any` / `unknown` view stores the value as it is
// into a binding of a declared type: a function, a union, the result of
// a compound operator, a name a closure captures, and a destructuring
// slot with a default. A value that fits the binding is written as it
// would be without the assertion.

let f: () => number = () => 1;
(f as any) = "not a function";
console.log(typeof f, f);

let u: number | string = 1;
(u as unknown) = true;
console.log(typeof u, u);

let m: number = 1;
(m as any) += "x";
console.log(typeof m, m);

let c: number = 1;
function put(): void {
  (c as any) = "captured";
}
put();
console.log(typeof c, c);

let fits: number = 1;
(fits as any) = 2;
console.log(fits + 1);

let k = 1;
[(k as any) = 0] = ["s"];
console.log(typeof k, k);

let d = 1;
[(d as any) = 5] = [];
console.log(typeof d, d);

let p = 1;
({ a: (p as any) = 5 } = { a: "t" });
console.log(typeof p, p);

let q = 1;
({ a: (q as any) = "dflt" } = {});
console.log(typeof q, q);
