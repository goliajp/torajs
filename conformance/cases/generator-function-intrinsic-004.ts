// A local binding that shadows a generator declaration's name is what
// the name reads inside its scope (§9.1.2.1 GetIdentifierReference), so
// `Object.getPrototypeOf` and `constructor` see the local's value, never
// %GeneratorFunction.prototype% / %GeneratorFunction%.

function* g() {
  yield 1;
}

function block(): boolean[] {
  const g = { a: 1 };
  return [Object.getPrototypeOf(g) === Object.prototype, g.constructor === Object];
}

function param(g: number[]): boolean[] {
  return [Object.getPrototypeOf(g) === Array.prototype, g.constructor === Array];
}

function outer(): () => boolean {
  const g = new Map<string, number>();
  return () => Object.getPrototypeOf(g) === Map.prototype;
}

console.log("block:", block().join(" "));
console.log("param:", param([1]).join(" "));
console.log("captured:", outer()());
const GFP = Object.getPrototypeOf(function* () {});
console.log("declaration:", Object.getPrototypeOf(g) === GFP, g.constructor === GFP.constructor);
