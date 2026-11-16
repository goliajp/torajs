// A class instance and a number stored in an object read through an
// object type whose fields are `any`: the reader reads each field off
// the object it holds, whatever representation the object keeps.
class P {
  constructor(public n: number, public s: string, public f: boolean) {}
}
const p = new P(3, "s", true);
function viaAny(o: { p: any; n: any }): void {
  console.log(o.p.n + 1, o.p.s, o.p.f, o.p === p, o.n * 2, typeof o.n);
}
viaAny({ p: p, n: 5 });
const box = { p: p, n: 5 };
viaAny(box);
const box2 = { p: p, n: 5.5 };
viaAny(box2);
const box3 = { p: p, n: 2 };
viaAny(box3);
const box4 = { p: p, n: 0 };
viaAny(box4);
console.log(box.n, box2.n, box3.n, box4.n);
