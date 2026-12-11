// un-annotated top-level aliases of built-in objects, read from the
// bodies of function declarations, methods, generators and async
// functions
const M = Map;
const P = Promise;
const X = Proxy;
const S = Set;
const O = Object;
const A = Array;
const T = Math;
let L = Map;

function readM(): any { return M; }
function newM(): any { const m = new M(); m.set(1, 2); return m.get(1); }
function callM(): any { return M.groupBy([1], (x: number) => x).get(1)[0]; }
function shadow(Map: number): any { return M; }
function isM(x: any): any { return x instanceof M; }
function kind(): any { return typeof M; }
function readL(): any { return L; }
function viaX(): any { return X.revocable({ c: 3 }, {}).proxy.c; }
function newX(): any { return new X({ a: 1 }, {}).a; }
function many(): any {
  return [new S([1, 2]).size, O.keys({ a: 1 }).length, A.isArray([]), T.max(1, 2), T === Math];
}
class C {
  m(): any { return new M(); }
}
function* gen(): any { yield new M(); }
async function later(): Promise<any> { return P.resolve(P === Promise); }
function early(): any { return Z; }

console.log(readM() === Map, readM() === M, newM(), callM(), shadow(1) === Map);
console.log(isM(new Map()), isM([]), kind(), readL() === Map);
console.log(viaX(), newX(), many().join(" "));
console.log(new C().m() instanceof Map, gen().next().value instanceof Map);
const m = new M<number, number>();
m.set(1, 2);
console.log(m.get(1), X === Proxy, X.length, S === Set);
try {
  console.log(early() === Set);
} catch (e) {
  console.log(e instanceof ReferenceError);
}
const Z = Set;
console.log(early() === Set);
later().then((v: any) => console.log(v));
