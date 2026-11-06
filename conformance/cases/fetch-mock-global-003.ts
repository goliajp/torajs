// `Object.defineProperty(globalThis, "fetch", …)` replaces the global
// object's property like an assignment does: a read and a call of the
// bare name both reach the double. Nothing is requested.

Object.defineProperty(globalThis, "fetch", {
  value: (u: string) => Promise.resolve("mock " + u),
  writable: true,
  configurable: true,
});
const f: any = fetch;
console.log(f === globalThis.fetch);
f("a").then((r: any) => console.log(r));
fetch("b").then((r: any) => console.log(r));
