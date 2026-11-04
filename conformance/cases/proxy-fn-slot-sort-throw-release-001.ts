// A comparator read out of a function slot that took an `any` value
// throws out of a sort: the array it was sorting is released when the
// loop lets go of it, so each turn's fresh array is freed.
type C = (a: number, b: number) => number;
const cs: C[] = [(a: number, b: number) => a - b];
cs[0] = ((a: number, b: number) => {
  if (a === 3 || b === 3) throw new Error("three");
  return a - b;
}) as any;
let caught = 0;
let total = 0;
for (let i = 0; i < 200000; i++) {
  const xs: number[] = [];
  for (let j = 0; j < 16; j++) xs.push((j * 7 + i) % 16);
  try {
    xs.sort(cs[0]);
  } catch (e) {
    caught++;
  }
  total += xs.length;
}
console.log("caught", caught, total);
const ys: number[] = [4, 1, 2];
console.log("sorted", ys.sort(cs[0]).join(), ys.sort(cs[0]) === ys);
