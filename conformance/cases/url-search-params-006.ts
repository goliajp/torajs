// a spread member's literal is read by its value, not by the spread
const s = { a: "1" };
console.log(new URLSearchParams({ ...s }).toString());
const t = { b: "2", c: "3" };
console.log(new URLSearchParams({ a: "1", ...t }).toString());
// the spread source's value may have members its type does not name
const wide = { b: "2", d: "4" };
const narrow: { b: string } = wide;
console.log(new URLSearchParams({ a: "1", ...narrow }).toString());
// a literal with a getter
console.log(
  new URLSearchParams({
    get g() {
      return "x";
    },
  }).toString(),
);
// a literal whose keys are the type's, in another order than enumerated
console.log(new URLSearchParams({ z: "1", 2: "b", 1: "a" }).toString());
