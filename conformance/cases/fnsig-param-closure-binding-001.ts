// A binding that copies a closure cell (by initializer or assignment)
// hands that cell to a fn-typed parameter, which must take the closure
// representation.
type F = (x: number) => number;
const dbl: F = x => x * 2;
function inc(x: number): number { return x + 1 }
function k(o?: F): number { return o ? o(3) : -1 }
function pick(c: boolean): F | undefined { return c ? dbl : undefined }
console.log(k(pick(true)), k(pick(false)))

let v: F | undefined = dbl;
console.log(k(v), k())

function m(o: F | undefined): number { return o ? o(4) : -2 }
let w: F | undefined = undefined;
console.log(m(v), m(w))

let late: F | undefined;
late = dbl;
const copy = late;
console.log(k(late), k(copy))

let mixed: F | undefined = inc;
console.log(k(mixed));
mixed = dbl;
console.log(k(mixed));
mixed = undefined;
console.log(k(mixed), k(inc))

function run(n: number): string {
  const add: F = x => x + n;
  let maybe: F | undefined;
  if (n > 1) maybe = add;
  return `${k(maybe)} ${k(add)}`
}
console.log(run(1), run(5))
