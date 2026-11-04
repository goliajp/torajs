// an `any` value pushed into, or stored into an element of, an array
// whose literal held only numbers: the element keeps the value as given
const a = [1, 2];
a.push(null as any);
console.log(a.length, a[2], a[0] + a[1]);
const b = [1, 2];
b[0] = null as any;
console.log(b[0], b.length, b[1] * 2);
let c = [0.5];
const u: any = undefined;
c.push(u);
c[3] = "s" as any;
console.log(c.length, c[1], c[2], c[3], typeof c[3]);
function f(v: any) {
  const xs = [1, 2, 3];
  xs[1] = v;
  xs.push(v);
  return xs.join("|") + "/" + typeof xs[1];
}
console.log(f("z"), f(null), f(7));
