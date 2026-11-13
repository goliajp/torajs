// a function with untyped parameters that nothing calls (a package
// export the program does not use) makes closures that call another
// such function: neither has an instance, and the closures never run,
// so the program builds and runs the rest
function isPrimitive(x) {
  return x === null || typeof x !== "object";
}
function describe(x) {
  return [x].map((k) => (isPrimitive(k) ? "primitive" : "object")).join();
}
function walk(x) {
  const keys = [x];
  function error() {
    return keys.map((k) => describe(k)).join(";");
  }
  return error();
}
function collect(xs) {
  return [1].map((k) => xs.push(k));
}
function used(n: number): number {
  return n * 2;
}
console.log(used(21));
