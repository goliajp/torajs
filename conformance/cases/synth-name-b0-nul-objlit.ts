const o = {
  ["x\0y"]() { return 1; },
  ["x\0z"]() { return 2; },
};
console.log(o["x\0y"]());
console.log(o["x\0z"]());
