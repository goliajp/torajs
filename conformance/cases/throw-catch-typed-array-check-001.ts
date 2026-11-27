// A catch parameter written with an array type checks the thrown
// array's elements against the element type before it binds: a
// `number` element is any number, fractions included; anything else
// is the TypeError.
//
// `catch (e: T)` with a T other than `any` / `unknown` is no
// TypeScript (TS1196); tr takes the annotation as the slot's type and
// raises a TypeError where the binding is made for a value the type
// does not describe. bun strips the annotation and binds whatever was
// thrown, so the `.expected` lines ending in "rejected true" differ
// from bun (bun prints "bound").

function nums(v: any): string {
  try {
    try { throw v; } catch (e: number[]) { return "bound " + e.length; }
  } catch (err) {
    return "rejected " + (err instanceof TypeError);
  }
}
function strs(v: any): string {
  try {
    try { throw v; } catch (e: string[]) { return "bound " + e.length; }
  } catch (err) {
    return "rejected " + (err instanceof TypeError);
  }
}
function objs(v: any): string {
  try {
    try { throw v; } catch (e: { v: number }[]) { return "bound " + e.length; }
  } catch (err) {
    return "rejected " + (err instanceof TypeError);
  }
}

console.log("[1.5]", nums([1.5]));
console.log("[1, 2.5]", nums([1, 2.5]));
console.log("[NaN, -0, 1e300]", nums([NaN, -0, 1e300]));
console.log("[]", nums([]));
console.log("holes", nums([1, , 3]));
console.log("[1, undefined]", nums([1, undefined]));
console.log("[1, \"a\"]", nums([1, "a"]));
console.log("[null]", nums([null]));
console.log("[true]", nums([true]));
console.log("[\"a\"] into string[]", strs(["a"]));
console.log("[1] into string[]", strs([1]));
console.log("[{v:1}] into {v:number}[]", objs([{ v: 1 }]));
console.log("[1] into {v:number}[]", objs([1]));
console.log("5 into number[]", nums(5));
