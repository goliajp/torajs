// an `any` value stored into an array of numbers, strings or booleans
// through a parameter, a field, a call's result or an element of an
// outer array: the element keeps the value as given
function put(xs: number[], v: any) {
  xs[0] = v;
  xs.push(v);
}
const a = [1, 2];
put(a, "3");
console.log(a[0], a[2], a.length, typeof a[0], a[0] + a[1]);
const b: number[] = [1, 2];
put(b, null);
console.log(b[0], b[2], typeof b[0]);
const o = { xs: [1, 2] };
const v: any = JSON.parse('"3"');
o.xs[0] = v;
o.xs.push(null as any);
console.log(o.xs[0], o.xs[2], typeof o.xs[0], o.xs.join("|"));
class K {
  ys: number[] = [4, 5];
  flags: boolean[] = [true];
}
const k = new K();
k.ys[1] = v;
k.ys.unshift(undefined as any);
k.flags.fill(JSON.parse("0"));
k.flags.splice(1, 0, JSON.parse('"y"'));
console.log(k.ys[0], k.ys[2], typeof k.ys[2], k.flags[0], typeof k.flags[0], k.flags[1]);
function mk() {
  return [1, 2];
}
const r = mk();
r[0] = JSON.parse("null");
r.splice(1, 0, JSON.parse('"x"'));
console.log(r[0], r[1], typeof r[1], r.length);
const g = [[1, 2], [3]];
g[0][0] = v;
g[1].push(null as any);
console.log(g[0][0], typeof g[0][0], g[1][1], g[1].length);
const names = [["p", "q"]];
names[0][1] = JSON.parse("7");
console.log(names[0][1], typeof names[0][1], names[0].join("+"));
function total(xs: number[]): number {
  let s = 0;
  for (const x of xs) s += x;
  return s;
}
const t = [1, 2, 3];
put(t, 4);
console.log(total(t), total([5, 6]));
const sp = [1, 2];
sp[0] = JSON.parse('"3"');
const copy = [...sp, 9];
console.log(copy[0], typeof copy[0], copy.length, sp.indexOf("3" as any));
