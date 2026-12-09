class A {
  ["x\0y"]() { return 1; }
  ["x\0z"]() { return 2; }
}
const a = new A();
console.log(a["x\0y"]());
console.log(a["x\0z"]());
