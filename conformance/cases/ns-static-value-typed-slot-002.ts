// a namespace-static function read into a binding annotated with a
// function type is called like the unannotated alias
const m: (a: number, b: number) => number = Math.max;
console.log(m(1, 5));
const r: () => number = Math.random;
console.log(r() < 1);
const p: (s: string, radix: number) => number = parseInt;
console.log(p("42", 10));
function inner(): void {
  const h: (x: number) => number = Math.sqrt;
  console.log(h(16));
}
inner();
let n: (a: number, b: number) => number = Math.min;
console.log(n(4, 2));
function sub(a: number, b: number): number {
  return a - b;
}
n = sub;
console.log(n(4, 2));
n = Math.max;
console.log(n(4, 9));
