// `map` keeps what its callback returns, and a `=> void` callback may
// hold a function that returns a value: the product holds those values.
function m(cb: (x: number) => void) {
  console.log([1, 2].map(cb));
}
m((x) => x * 2);
m((x) => [x]);
m((x) => {
  console.log("side", x);
});

const h: (s: string) => void = (s) => s + "!";
console.log(["a", "b"].map(h));

// a slot holding only bodies that return nothing still maps to undefined
function quiet(cb: (x: number) => void) {
  console.log([3].map(cb));
}
quiet((x) => {
  console.log("q", x);
});
