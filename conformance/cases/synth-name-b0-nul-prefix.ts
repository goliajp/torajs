class P {
  x() { return "plain"; }
  ["x\0y"]() { return "nul"; }
}
const p = new P();
console.log(p.x());
console.log(p["x\0y"]());
