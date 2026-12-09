class S {
  static ["x\0y"]() { return 1; }
  static ["x\0z"]() { return 2; }
}
console.log(S["x\0y"]());
console.log(S["x\0z"]());
