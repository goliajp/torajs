// A local binding that shadows an async function declaration's name is
// what the name reads inside its scope (§9.1.2.1 GetIdentifierReference),
// so `Object.getPrototypeOf` and `constructor` see the local's value,
// never %AsyncFunction.prototype% / %AsyncFunction%.

async function af() {
  return 1;
}

function block(): boolean[] {
  const af = { a: 1 };
  return [Object.getPrototypeOf(af) === Object.prototype, af.constructor === Object];
}

function param(af: number[]): boolean[] {
  return [Object.getPrototypeOf(af) === Array.prototype, af.constructor === Array];
}

function outer(): () => boolean {
  const af = new Map<string, number>();
  return () => Object.getPrototypeOf(af) === Map.prototype;
}

console.log("block:", block().join(" "));
console.log("param:", param([1]).join(" "));
console.log("captured:", outer()());
const AFP = Object.getPrototypeOf(async function () {});
console.log("declaration:", Object.getPrototypeOf(af) === AFP, af.constructor === AFP.constructor);
