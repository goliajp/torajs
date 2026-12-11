// a member call through a binding that holds a built-in constructor or
// namespace object reads the member off that value
const P = Promise;
const M = Map;
const O = Object;
const A = Array;
const N = Number;
const S = String;
const Y = Symbol;
const D = Date;
const B = BigInt;
const U = Uint8Array;
let L = Object;

function local(): string {
  const Q = Map;
  const m = Math;
  const j = JSON;
  return j.stringify([Q.groupBy([1, 2, 3], (x: number) => x % 2).get(1).length, m.max(1, 2)]);
}

function reads(): any {
  return M;
}

console.log(M.groupBy([1, 2, 3], (x: number) => x % 2).get(1).length, reads() === Map);
console.log(O.keys({ a: 1, b: 2 }).length, O.entries({ a: 1 })[0][0], O.is(0, -0), L.values({ a: 7 })[0]);
console.log(A.from("ab").length, A.from([1, 2], (x: number) => x * 2)[1], A.of(1, 2).length, A.isArray([]));
console.log(N.isInteger(1), N.parseFloat("1.5"), N.parseInt("ff", 16), N.MAX_SAFE_INTEGER);
console.log(S.fromCharCode(65), Y.for("a") === Symbol.for("a"), D.UTC(2020, 0), B.asIntN(8, 255n));
console.log(U.from([1, 2]).length, U.of(1).length, local());
const ks: string[] = O.keys({ x: 1, y: 2 });
const n: number = N.parseFloat("2.5");
const xs: number[] = A.from([1, 2], (x: number) => x + 1);
console.log(ks.join(","), n + 1, xs[0] + xs[1]);
try {
  O.keys(null);
} catch (e: any) {
  console.log(e.name);
}
try {
  (M as any).nope(1);
} catch (e: any) {
  console.log(e.name);
}
const p: Promise<number> = P.resolve(1);
p.then((v: number) => P.all([v, P.resolve(2)]))
  .then((v: any) => {
    console.log(v.length);
    return P.reject(new Error("x"));
  })
  .catch((e: any) => console.log(e.message));
