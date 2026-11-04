// A top-level binding spelled like a built-in global (`fs`, `process`)
// is the program's own: a function expression reads it as it reads any
// other top-level binding, also when no named function does.
type F = (x: number) => number;
const fs: F[] = [(x: number) => x + 1, (x: number) => x * 2];
const run = () => fs[1](3) + fs.length;
console.log(run());
const viaFnExpr = function () {
  return fs[0](20);
};
console.log(viaFnExpr());
let process = 5;
const bump = () => {
  process += 1;
  return process;
};
console.log(bump(), bump(), process);
const nested = () => () => fs.map((f) => f(1)).join();
console.log(nested()());
