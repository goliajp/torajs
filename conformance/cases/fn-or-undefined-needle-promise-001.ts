// a declared F | undefined value in includes and Promise.resolve
type F = (x: number) => number;
function a1(x: number): number { return x + 10; }
let u: F | undefined = undefined;
if (Math.random() > 2) u = a1;
console.log([a1, undefined].includes(u));
const p = Promise.resolve(u);
p.then((v) => console.log("then", v));
