// An empty array literal passed to a parameter of a declared array type,
// bare or as a field of an object literal argument, is allocated in the
// parameter's layout, with the calls and function values at top level.
type H = { xs: number[] };

function fill(xs: number[]): number[] {
  xs.push(1);
  return xs;
}

function fillH(h: H): H {
  h.xs.push(1);
  return h;
}

console.log({ v: fill([]) });
console.log(fillH({ xs: [] }));

const f: (xs: number[]) => number[] = fill;
console.log({ v: f([]) });
const g = fillH;
console.log(g({ xs: [] }));

const add = (xs: number[]): number[] => {
  xs.push(2);
  return xs;
};
console.log({ v: add([]) });
const addH = (h: H): H => {
  h.xs.push(2);
  return h;
};
console.log(addH({ xs: [] }));
