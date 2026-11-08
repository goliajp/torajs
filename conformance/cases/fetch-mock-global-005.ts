// `Object.defineProperties(globalThis, { fetch: … })` replaces the
// global object's fetch property, configurable or not, and a bare call
// that follows reaches the double. Nothing is requested.

Object.defineProperties(globalThis, {
  fetch: {
    value: (u: string) => Promise.resolve("mock " + u),
    writable: true,
    configurable: true,
  },
});
fetch("a").then((r: any) => console.log(r));
fetch("b").then((r: any) => console.log(r));
