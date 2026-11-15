// A class instance seen through an object type whose field is `any`: a
// string written through that name is what the instance's own
// receivers read.
class C {
  n = 5;
}
const c = new C();
const o: { n: any } = c;
console.log(o.n, c.n);
o.n = "x";
console.log(c.n, typeof c.n, o.n);
function read(v: C): string {
  return typeof v.n;
}
console.log(read(c));
