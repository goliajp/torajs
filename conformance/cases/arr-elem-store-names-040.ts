// the value of a call that returns undefined, assigned to an optional number field, reads back as undefined
function f(): undefined {
  return undefined;
}
const show = (r: number | undefined) => console.log(r === undefined, r === null, typeof r);
const o: { k: number | undefined } = { k: 1 };
o.k = f();
show(o.k);
o.k = 2;
show(o.k);
class C {
  k: number | undefined = 1;
}
const p = new C();
p.k = f();
show(p.k);
p.k = void 0;
show(p.k);
