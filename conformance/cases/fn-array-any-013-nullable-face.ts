// A function value stored into a function binding of another face where
// either side admits `undefined` or `null`: the binding's annotation
// spells a face the stored function was not compiled in, so a call
// through it answers what the stored function returns.
type F = (x: number) => number;
type G = (x: number) => unknown;
const fu: F | undefined = (x) => x + 1;
const g: G | undefined = fu;
console.log(g!(1));
const f: F = (x) => x * 2;
const g2: G | undefined = f;
console.log(g2 ? g2(3) : "none");
const gn: G | null = f;
console.log(gn === null, gn ? gn(4) : "none");

let h: G | undefined;
console.log(h === undefined);
h = fu;
console.log(h!(2));
h = f;
console.log(h!(4));
