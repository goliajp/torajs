// an any value stored into a possibly-null array (an optional field,
// a Map value, a narrowed local) and through a method or setter: the
// element keeps the value as given
function src(k: number): any {
  const t: any[] = [null, undefined, "3"];
  return t[k];
}
class K { xs?: number[] = [1, 2]; }
const k = new K();
function put(o: K, v: any) { if (o.xs) { o.xs[0] = v; o.xs.push(v); } }
put(k, src(2));
console.log(k.xs![0], typeof k.xs![0], k.xs![2], k.xs!.length);
const m = new Map<string, number[]>();
m.set("a", [1, 2]);
const r = m.get("a");
if (r) r[1] = src(2);
m.get("a")!.push(src(0));
console.log(m.get("a")![1], typeof m.get("a")![1], m.get("a")![2]);
class S { ys: number[] = [1]; put(v: any) { this.ys[0] = v; } set y(v: any) { this.ys.push(v); } }
const s = new S(); s.put(src(2)); s.y = src(0);
console.log(s.ys[0], typeof s.ys[0], s.ys[1]);
function q1(o: K, v: any) { o.xs?.push(v); }
const k6 = new K(); q1(k6, src(2));
console.log(k6.xs![2], typeof k6.xs![2]);
function q2(xs: number[] | null, v: any) { xs?.fill(v, 1); }
const b2 = [1, 2]; q2(b2, src(2));
console.log(b2[1], typeof b2[1]);
function q3(xs: number[] | undefined, v: any) { if (xs !== undefined) xs[0] = v; }
const b3 = [1, 2]; q3(b3, src(0));
console.log(b3[0], typeof b3[0]);
const m2 = new Map<string, number[]>();
m2.set("a", [1, 2]);
function q4(mm: Map<string, number[]>, v: any) { mm.get("a")?.push(v); }
q4(m2, src(2));
console.log(m2.get("a")![2], typeof m2.get("a")![2]);
function q5(o: K, v: any) { const r = o.xs; if (r) r.splice(0, 1, v); }
const k7 = new K(); q5(k7, src(2));
console.log(k7.xs![0], typeof k7.xs![0]);
