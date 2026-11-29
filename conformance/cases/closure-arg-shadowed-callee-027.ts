// The shapes of the shadowed-callee cases with the top-level function
// renamed: the calls through the local binding answer the same.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function opTop(n: number, a: (s: number) => number) { return a(n) * 100; }
function user00(fs00: Op[]) { let r = 0; for (const op of fs00) { r = op(1, (x: any) => x + 1); } return r; }
console.log(user00([(n: number, f: F) => f(n)]), opTop(2, (s) => s + 1));
function user01(fs01: Op[]) { const op = fs01[0]; return op(1, (x: any) => x + 1); }
console.log(user01([(n: number, f: F) => f(n)]), opTop(2, (s) => s + 1));
function user02(fs02: Op[]) { const [op] = fs02; return op(1, (x: any) => x + 1); }
console.log(user02([(n: number, f: F) => f(n)]), opTop(2, (s) => s + 1));
function user03(o: { op: Op }) { const { op } = o; return op(1, (x: any) => x + 1); }
console.log(user03({ op: (n: number, f: F) => f(n) }), opTop(2, (s) => s + 1));
function user04() { const op = (n: number, f: F) => f(n); return op(1, (x: any) => x + 1); }
console.log(user04(), opTop(2, (s) => s + 1));
function user05(fs05: Op[]) { const op: Op | undefined = fs05[0]; if (op) { return op(1, (x: any) => x + 1); } return -1; }
console.log(user05([(n: number, f: F) => f(n)]), opTop(2, (s) => s + 1));
function user06(fs06: Op[]) { const op = fs06[0]; const g06 = () => op(1, (x: any) => x + 1); return g06(); }
console.log(user06([(n: number, f: F) => f(n)]), opTop(2, (s) => s + 1));
const fs07: Op[] = [(n: number, f: F) => f(n)];
{ const op = fs07[0]; console.log(op(1, (x: any) => x + 1)); }
console.log(opTop(2, (s) => s + 1));
function user08(fs08: Op[]) { let op = fs08[0]; op = fs08[1]; return op(1, (x: any) => x + 1); }
console.log(user08([(n: number, f: F) => f(n), (n: number, f: F) => f(n) + 10]), opTop(2, (s) => s + 1));
function user09(os: { op: Op }[]) { let r = 0; for (const { op } of os) { r = op(1, (x: any) => x + 1); } return r; }
console.log(user09([{ op: (n: number, f: F) => f(n) }]), opTop(2, (s) => s + 1));
function user10(fs10: Op[]) { return fs10.map((op) => op(1, (x: any) => x + 1))[0]; }
console.log(user10([(n: number, f: F) => f(n)]), opTop(2, (s) => s + 1));
function user11(fs11: Op[]) { let r = 0; for (const op of fs11) { const g11 = () => op(1, (x: any) => x + 1); r = g11(); } return r; }
console.log(user11([(n: number, f: F) => f(n)]), opTop(2, (s) => s + 1));
class K12 { run(op: Op) { return op(1, (x: any) => x + 1); } }
console.log(new K12().run((n: number, f: F) => f(n)), opTop(2, (s) => s + 1));
const user13 = (fs13: Op[]) => { const op = fs13[0]; return op(1, (x: any) => x + 1); };
console.log(user13([(n: number, f: F) => f(n)]), opTop(2, (s) => s + 1));
function user14(op: Op) { return op(1, (x: any) => x + 1); }
console.log(user14((n: number, f: F) => f(n)), opTop(2, (s) => s + 1));
function user15(f: Op) { try { throw f; } catch (op: any) { return op(1, (x: any) => x + 1); } }
console.log(user15((n: number, f: F) => f(n)), opTop(2, (s) => s + 1));
function user16() { function op(n: number, f: F) { return f(n); } return op(1, (x: any) => x + 1); }
console.log(user16(), opTop(2, (s) => s + 1));
function user17(fs17: Op[]) { const op: any = fs17[0]; return op(1, (x: any) => x + 1); }
console.log(user17([(n: number, f: F) => f(n)]), opTop(2, (s) => s + 1));
function userE0(fs: ((f: (x: number) => number) => number)[]) {
  for (const op of fs) { return op((x: any) => x); }
}
console.log(userE0([(f: (x: number) => number) => f(1)]));
function userE1(fs: ((f: (x: number) => number) => number)[]) { const op = fs[0]; return op((x: any) => x); }
console.log(userE1([(f: (x: number) => number) => f(1)]));
function userh2a<T>(fsh2a: Op[], t: T) { const op = fsh2a[0]; const gh2a = () => op(1, (x: any) => x + 1); console.log(t); return gh2a(); }
console.log(userh2a([(n: number, f: F) => f(n)], 5), userh2a([(n: number, f: F) => f(n)], "s"), opTop(2, (s) => s + 1));
function userh2b<T>(fsh2b: Op[], t: T) { const op = fsh2b[0]; console.log(t); return op(1, (x: any) => x + 1); }
console.log(userh2b([(n: number, f: F) => f(n)], 5), userh2b([(n: number, f: F) => f(n)], "s"), opTop(2, (s) => s + 1));
