// A cast moves no function, and neither does the binding or parameter
// the cast value flows on into: a `=> void` slot's closure literal cast
// to a face whose calls read a return answers its value wherever that
// face is called from: through a typed binding, a typed parameter, a
// map, a generic body or a class field.
const cb: () => void = () => [1, 2];

const fs: (() => number[])[] = [cb] as (() => number[])[];
console.log(fs[0]());
const o: { f: () => number[] } = { f: cb } as { f: () => number[] };
console.log(o.f());
function run(g: (() => number[]) | undefined) {
  return g!();
}
console.log(run(cb as (() => number[]) | undefined));
const top = cb as () => number[];
console.log(top());
const kept: () => number[] = cb as () => number[];
console.log(kept());

const m = new Map([["a", cb]]) as Map<string, () => number[]>;
console.log(m.get("a")!());

function first<T>(xs: T[]): T {
  return xs[0];
}
console.log(first([cb] as (() => number[])[])());
function callFirst<T>(x: T) {
  return (x as unknown as (() => number[])[])[0]();
}
console.log(callFirst([cb]));

class Box {
  constructor(public f: () => number[]) {}
  call(): number[] {
    return this.f();
  }
}
console.log(new Box(cb as () => number[]).call());

let n = 0;
for (let i = 0; i < 1000; i++) n += (fs[0]() as number[]).length;
console.log(n);
