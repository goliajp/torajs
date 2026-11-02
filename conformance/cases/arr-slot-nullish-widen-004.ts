// a binding declared inside an arrow function or a function
// expression widens when a store there, or in a closure it builds,
// hands it null elements
const ar = () => {
  let a = [1, 2];
  a = [null, 2];
  return a;
};
const fe = function () {
  let b = ["x"];
  b = [undefined, "y"];
  return b;
};
console.log(ar()[0], ar()[1], fe()[0], fe()[1]);

const nest = () => {
  let c = [1];
  const inner = () => {
    c = [null, 3];
  };
  inner();
  return c;
};
console.log(nest()[0], nest()[1]);

[1, 2].forEach((i) => {
  let d = [i];
  d = [null, i];
  console.log(d[0], d[1]);
});
