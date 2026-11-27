// A catch parameter written with an array type binds the thrown array
// itself inside a function body too, and refuses a value that is no
// array.
//
// `catch (e: T)` with a T other than `any` / `unknown` is no
// TypeScript (TS1196); tr takes the annotation as the slot's type and
// raises a TypeError where the binding is made for a value the type
// does not describe. bun strips the annotation and binds whatever was
// thrown, so the `.expected` line "number into number[]" differs from
// bun (bun prints "bound 5").

function run(): void {
  const xs = [1, 2, 3];
  let keep: number[] = [];
  try { throw xs; } catch (e: number[]) { keep = e; e.push(4); }
  console.log(xs.length, keep.length, keep === xs);
}
run();

function first(ys: number[]): number {
  try { throw ys; } catch (e: number[]) { e[0] = 100; return e.length; }
}
const zs = [5, 6];
console.log(first(zs), zs[0]);

function refuse(v: any): string {
  try {
    try { throw v; } catch (e: number[]) { return "bound " + e; }
  } catch (err) {
    return "rejected " + (err instanceof TypeError);
  }
}
console.log("number into number[]", refuse(5));
console.log("array into number[]", refuse([8]));
