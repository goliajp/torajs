function f(x: number): number { return x + 1; }
function __boxed_f(x: number): number { return x + 100; }
const g: any = f;
console.log(g(1), [1].map(f)[0], __boxed_f(1));
