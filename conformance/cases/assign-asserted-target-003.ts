// A plain `=` through an `any` / `unknown` view stores the value as it
// is, whatever the binding was declared: SetMutableBinding converts
// nothing, so the binding then holds a value of another type.

let n = 1;
(n as any) = "s";
console.log(n, typeof n);

let s = "a";
(<any>s) = 42;
console.log(s, typeof s);

let b: boolean = true;
(b as unknown) = 0;
console.log(b, typeof b);

let fits = 1;
(fits as any) = 2;
console.log(fits + 1);

const o: { v: number } = { v: 1 };
(o.v as any) = 7;
(o["v"] as unknown) = o.v * 2;
console.log(o.v, typeof o.v);

let d: number | undefined;
d! = 3;
(d as number) = d + 1;
console.log(d);
