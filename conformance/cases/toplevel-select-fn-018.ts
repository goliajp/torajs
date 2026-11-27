function h(x: number): number { return x / 2; }
function d(x: number): number { return x * 1.5; }
const sel = process.argv.length < 99;
function arrowPre() { const h = () => "L" + f(2); return h(); }
function nestedPre() { function h() { return "N" + f(2.5); } const k = () => h(); return k(); }
function selfPre() { const h = () => "[" + f(3) + "|" + f(3.5) + "]"; return h(); }
const f = sel ? h : d;
function arrowPost() { let h = () => "M" + f(4); const k = () => { return h(); }; return k(); }
function paramPost(h: () => string) { return h(); }
function capturePost() { const h = () => "C" + f(5); const k = () => h(); return k(); }
console.log(arrowPre(), nestedPre(), selfPre(), arrowPost(), paramPost(() => "P" + f(6)), capturePost());
console.log(typeof arrowPre(), typeof paramPost(() => "Q"), f(7), f(0.5), h(9), d(2));
