// a value of another kind stored into an array of numbers through
// Reflect.set or a method of Array.prototype run with call: the element
// keeps the value as given
function src(k: number): any {
  const t: any[] = [null, undefined, "3"];
  return t[k];
}
function f1(a: number[]) {
  Array.prototype.push.call(a, src(2));
}
const a = [1, 2];
f1(a);
console.log(a[2], typeof a[2], a.length);
const b = [1, 2];
Array.prototype.push.call(b, "x");
console.log(b[2], typeof b[2], b.length);
function f2(xs: number[], v: any) {
  Array.prototype.splice.call(xs, 0, 1, v);
  Array.prototype.fill.call(xs, v, 1, 2);
  Array.prototype.unshift.call(xs, 0.5);
}
const c = [0.5, 1.5, 2.5];
f2(c, src(0));
console.log(c[0], c[1], c[2], c[3], c.length);
function f3(a: number[]) {
  Reflect.set(a, 0, src(0));
}
const d = [1, 2];
f3(d);
console.log(d[0], typeof d[0], d[1]);
class K {
  v: number[] = [1.5, 2.5];
}
const k = new K();
function f4(o: K) {
  Reflect.set(o.v, 1, src(2));
}
f4(k);
let sum = 0;
for (let i = 0; i < 1; i++) sum += k.v[i];
console.log(sum, k.v[1], typeof k.v[1]);
