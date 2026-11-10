// A local binding that shadows a plain function declaration's name is
// what the name reads inside its scope (§9.1.2.1 GetIdentifierReference),
// so `Object.getPrototypeOf` and `constructor` see the local's value,
// never %Function.prototype% / %Function%.

function f() {
  return 1;
}

function block(): boolean[] {
  const f = { a: 1 };
  return [Object.getPrototypeOf(f) === Object.prototype, f.constructor === Object];
}

function param(f: number[]): boolean[] {
  return [Object.getPrototypeOf(f) === Array.prototype, f.constructor === Array];
}

function outer(): () => boolean {
  const f = new Map<string, number>();
  return () => Object.getPrototypeOf(f) === Map.prototype;
}

console.log("block:", block().join(" "));
console.log("param:", param([1]).join(" "));
console.log("captured:", outer()());
console.log("declaration:", Object.getPrototypeOf(f) === Function.prototype, f.constructor === Function);
