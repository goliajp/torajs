// A binding that holds a closure does not make every read of the same
// name a closure: each read names its own declaration, so the
// top-level function `h` stays the function itself wherever it is
// read as a value (an argument, a default, a return).
type F = (x: number) => number;
function h(x: number): number { return x / 2; }
function g(x: number): number { return x * 10; }
function mk(k: number): F { return (y: number) => y + k; }
function op(f: F) { return f(1); }

function lit() { const h = () => "x"; return h(); }
function called() { const h = mk(1); return h(1); }
function assigned() { let h: F = (y) => y; h = mk(2); return h(1); }
function aliased() { const h = g; return op(h); }
function relayed(fs: F[]) { const h = g; fs.push(h); return fs[0](1); }
function gen() { const h = function* () { yield 1; }; return [...h()].length; }
const arrow = () => { const h = (s: string) => s + "!"; return h("a"); };
function own() { const h = (x: number) => x + 7; return op(h); }
function caught() { try { throw 1; } catch (h) { return h; } }
function byParam(h: F) { return h(1); }

function dflt(k: F = h) { return k(8); }
function pick(c: boolean): F { if (c) { return (x) => x + 100; } return h; }
function blockArg() { const r = op(h); { const h = () => "y"; console.log(h()); } return r; }
function blockDflt(k: F = h) { { const h = () => "z"; console.log(h()); } return k(8); }
function nested() { const h = (x: number) => x + 3; function t(k: F = h) { return k(1); } return t(); }

console.log(lit(), called(), assigned(), aliased(), relayed([]), gen(), arrow(), own(), caught());
console.log(byParam((x) => x + 1), op((x) => x + 2));
console.log(op(h), dflt(), pick(false)(8), pick(true)(8));
console.log(blockArg());
console.log(blockDflt());
console.log(nested());
