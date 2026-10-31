// An arrow inside a generic function names the function's type
// parameter, which shadows a top-level alias of the same name.
type T = { a: number };
function w<T>(v: T): T[] { const f = (x: T): T[] => [x, x]; return f(v); }
console.log(w(3), w("s").join("+"));
function k<T>(v: T): string { const g = (x: T): string => typeof x + ":" + String(x); return g(v); }
console.log(k(1.5), k("q"), k(true));
const o: T = { a: 2 };
console.log(o.a);
