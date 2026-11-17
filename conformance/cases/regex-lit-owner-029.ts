// Each call reads a super property keyed by a regex literal, then
// allocates a same-sized regex the method hands back: a key released
// one time too many frees that new regex's cell when the method
// returns, and the caller's later reads see a reused cell.
// Position: a super property key in an object literal method.

function f(s: string, pat: string, n: number): void {
  const p: any = { "/ab+c/g": "hit" + n };
  const o: any = {
    m(q: string) {
      const k = super[/ab+c/g];
      const y = new RegExp(q, "g");
      return [k, y];
    },
  };
  Object.setPrototypeOf(o, p);
  const got: any = o.m(pat + "d");
  const z1 = new RegExp(pat + "e", "y");
  const z2 = new RegExp(pat + "f", "i");
  const z3 = "zz" + "yy" + n;
  console.log(got[0], got[1].source, got[1].flags, got[1].test(s));
  console.log(z1.source, z1.flags, z2.source, z3);
  const r = /ab+c/g;
  console.log(r.source, r.flags, r.lastIndex, r.test(s));
}
for (let i = 0; i < 3; i++) f("xabbc", "ab+", i);
