// Each call stores a regex literal through a super property write,
// allocates a few same-sized objects, then reads the stored value and
// uses the same literal again: the stored value must keep the object
// alive after the method returns.
// Position: a super property assignment in a class whose heritage is
// a function value, so the base is read at run time.

function P(this: any) {}
const Q: any = P;
class B extends Q {
  m(): void {
    super.x = /ab+c/g;
  }
}

function f(s: string, n: number): void {
  const b: any = new B();
  b.m();
  const y1 = new RegExp("ab+d", "g");
  const z1 = new RegExp("ab+d", "y");
  const z2 = "zz" + "yy" + n;
  console.log(b.x.source, b.x.flags, b.x.lastIndex, b.x.test(s), b.x.lastIndex);
  console.log(y1.source, z1.flags, z2);
  const r = /ab+c/g;
  console.log(r.source, r.flags, r.lastIndex, r.test(s), r === b.x);
}
for (let i = 0; i < 3; i++) f("xabbc", i);
