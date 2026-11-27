function a(x: number) { return x + 1; }
function src() { return "abc"; }
function obj() { return { s: "q", t: 2 }; }
function fn() { return (s: string) => s + "!"; }
function b(o: { n: number }) { return o.n; }
function c(f: (n: number) => number) { return f(1); }
function retNum() { const x = src(); const g = () => x; return g(); }
function letNum() { const x = src(); const g = () => { let v = x; return v; }; return g(); }
function retShape() { const o = obj(); const g = () => o; return g(); }
function letShape() { const o = obj(); const g = () => { let v = o; return v; }; return g(); }
function retFn() { const f = fn(); const g = () => f; return g(); }
function letFn() { const f = fn(); const g = () => { let v = f; return v; }; return g(); }
console.log(retNum(), typeof retNum(), letNum(), a(2));
console.log(JSON.stringify(retShape()), letShape().s, letShape().t, b({ n: 1 }));
console.log(retFn()("x"), typeof letFn()("y"), c((n) => n + 1));
