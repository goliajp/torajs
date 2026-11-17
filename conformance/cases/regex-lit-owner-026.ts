// Each call stores a regex literal through a super property write,
// allocates a few same-sized objects, then reads the stored value and
// uses the same literal again: the stored value must keep the object
// alive after the method returns, or those reads see a reused cell.
// Position: a super property assignment in an object literal method,
// whose base is read at run time.

function f(s: string, n: number): void {
  const o: any = {
    m() {
      super.x = /ab+c/g;
    },
  };
  o.m();
  const y1 = new RegExp("ab+d", "g");
  const z1 = new RegExp("ab+d", "y");
  const z2 = "zz" + "yy" + n;
  console.log(o.x.source, o.x.flags, o.x.lastIndex, o.x.test(s), o.x.lastIndex);
  console.log(y1.source, z1.flags, z2);
  const r = /ab+c/g;
  console.log(r.source, r.flags, r.lastIndex, r.test(s), r === o.x);
}
for (let i = 0; i < 3; i++) f("xabbc", i);
