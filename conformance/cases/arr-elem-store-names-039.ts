// the value of a call that returns undefined, assigned to a member of an any or of a field annotated any, reads back as undefined
function f(): undefined {
  return undefined;
}
const show = (r: any) => console.log(r === undefined, r === null, typeof r);
const a: any = { k: 1 };
a.k = f();
show(a.k);
console.log("k" in a);
const b: { k: any } = { k: 1 };
b.k = f();
show(b.k);
const c: any = { k: 1 };
c.k = undefined;
show(c.k);
c.k = null;
show(c.k);
