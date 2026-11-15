// a demoted call whose receiver is still an instance of the class keeps
// the typed non-literal default that only the call site can fill
class S {
  m(k: number, v: number[] = []): number {
    return k + v.length;
  }
}
const s = new S();
console.log((s as any).m(1));
const xs: any[] = [s];
console.log(xs[0].m(2));
console.log(s.m(3, [1, 2]));
