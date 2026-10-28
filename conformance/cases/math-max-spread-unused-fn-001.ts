// A function nothing calls holds the only `Math.max(...a)` /
// `Math.min(...a)`: the whole-array reducers the spread lowers to go
// with it, and the program that does run is unaffected.
function widest(a: number[]): number {
  return Math.max(...a) - Math.min(...a);
}

const xs: number[] = [3, 1, 4, 1, 5];
let sum = 0;
for (const x of xs) sum += x;
console.log(sum);
console.log(typeof widest);
