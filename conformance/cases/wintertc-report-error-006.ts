// reportError and the handlers are properties of the global object
// (WinterTC Minimum Common API §5.2): a handler written through
// globalThis is the one a bare read sees and the one reportError calls.
// bun 1.4.4 never calls `onerror`, so the expected output is written
// from the spec.
const g: any = globalThis;
console.log(typeof globalThis.reportError, typeof g.onerror, g.onerror);
g.onerror = (m: any) => {
  console.log("onerror", m);
  return true;
};
console.log(typeof onerror, g.onerror === onerror);
globalThis.reportError(new TypeError("t"));
console.log("onerror" in globalThis, "reportError" in globalThis, "addEventListener" in globalThis);
onerror = null;
console.log(g.onerror);
