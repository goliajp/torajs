function a(x: number) { return x + 1; }
function ret(x) { const g = () => x; return g(); }
function viaLet(x) { const g = () => { let v = x; return v; }; return g(); }
const r = ret("abc");
const l = viaLet("def");
console.log(r, typeof r, r + "!", l, typeof l, l + "?", a(2));
