// One TS instantiation minted at two widths (`Box<number>` from an
// integer and from a fraction) stays one slot population, so a
// receiver holding either reads one agreed width.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
}
class Loud<T> extends Box<T> {
  get(): T { console.log("loud"); return this.v; }
}
function sum(xs: Box<number>[]): number {
  let s = 0;
  for (const x of xs) s += x.get();
  return s;
}
const ints: Box<number>[] = [new Box<number>(1), new Loud<number>(2)];
const flts: Box<number>[] = [new Box<number>(0.5), new Loud<number>(0.25)];
console.log(sum(ints));
console.log(sum(flts));
const mixed: Box<number>[] = [ints[0], flts[1]];
console.log(sum(mixed));
