// node:test's mock reached only through a dynamic import's namespace is
// the module's own tracker: its functions record their calls; the
// expected output is Node's
const f: any = (await import("node:test")).mock.fn((a: number, b: number) => a + b);
console.log("result", f(2, 3));
console.log("calls", f.mock.callCount(), JSON.stringify(f.mock.calls[0].arguments));
const nt: any = await import("node:test");
const g: any = nt.default.mock.fn();
g("x");
console.log("default's mock", g.mock.callCount(), nt.mock === nt.default.mock);
