// `unshift`, `splice`, `fill` and a compound store handing an array of
// numbers an `any` value: each element keeps the value as given
const anyv: any = "3";
const c = [1.5];
c.unshift(anyv);
console.log(c.join(","), typeof c[0], c.length);
const d = [1, 2, 3, 4];
const removed = d.splice(1, 2, anyv, null as any);
console.log(d.join(","), d[2], removed.join(","), typeof d[1]);
const e = [0, 0, 0];
e.fill(anyv, 1);
console.log(e.join(","), typeof e[1], e[0] + 1);
const h = [5, 6];
h[0] += anyv;
console.log(h[0], typeof h[0], h[1]);
const k: number[] = [1, 2];
k.fill(null as any);
console.log(k[0], k[1], k.length);
