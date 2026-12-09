class Q {
  ["x\0y"]() { return "nul"; }
  x() { return "plain"; }
}
const q = new Q();
console.log(q.x());
console.log(q["x\0y"]());
