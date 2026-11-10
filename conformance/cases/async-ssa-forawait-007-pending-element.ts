// A `for await` in an async function over an array of typed promises
// whose middle element is still pending when the loop reaches it; a
// `.then` chain settles it a few jobs later. The loop suspends on that
// element, then reads 1, 2 and 3 in order, and the synchronous code
// after the call runs first.
let resLater: (v: number) => void = () => {};
const later: Promise<number> = new Promise<number>((r) => {
  resLater = r;
});
async function h(ps: Promise<number>[]): Promise<number> {
  let sum = 0;
  for await (const x of ps) {
    console.log("x", x);
    sum = sum + x;
  }
  console.log("sum", sum);
  return sum;
}
h([Promise.resolve(1), later, Promise.resolve(3)]).then((s) => console.log("done", s));
Promise.resolve(0)
  .then(() => console.log("tick 1"))
  .then(() => console.log("tick 2"))
  .then(() => resLater(2));
console.log("sync");
