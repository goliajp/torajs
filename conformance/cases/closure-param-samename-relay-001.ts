// `const r = h` relays the binding `h` names where it is written: a
// local closure or a parameter that shares a top-level function's name
// is not that function.
type F = (x: number) => number;
function h(x: number): number { return x / 2; }

function pushed(fs: F[]) { const h = (x: number) => x + 7; const r = h; fs.push(r); return fs[0](1); }
function typed() { const h = (x: number) => x + 7; const r = h; return typeof r + " " + r(1); }
function param(h: F, fs: F[]) { const r = h; fs.push(r); return fs[0](1); }
function top(fs: F[]) { const r = h; fs.push(r); return fs[0](4); }
console.log(pushed([]), typed(), param((x) => x + 7, []), top([]), h(4));
