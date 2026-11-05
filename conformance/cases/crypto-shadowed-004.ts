// A program whose only `crypto` is a parameter of its own reads that
// parameter.
function digest(crypto: number[]): number {
  let sum = 0;
  for (const x of crypto) {
    sum += x;
  }
  return sum;
}
console.log(digest([1, 2, 3]));
