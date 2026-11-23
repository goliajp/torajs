// An array whose storage is already out of line grows again inside the
// comparator; a comparator read out of an any slot; an any array whose
// default compare runs a toString that empties it.
interface P { id: number; tag: string }
const xs: P[] = [];
for (let i = 0; i < 40; i++) xs.push({ id: (i * 17) % 41, tag: "t" + i });
let done = false;
xs.sort((a: P, b: P): number => {
  if (!done) { done = true; for (let k = 0; k < 200; k++) xs.push({ id: 1000 + k, tag: "g" + k }); }
  return a.id - b.id;
});
let sum = 0;
for (const p of xs) sum += p.id + p.tag.length;
console.log("grow", xs.length, xs.slice(0, 5).map((p) => p.id).join(","), sum);

const box: any = { cmp: null };
const ys: number[] = [9, 4, 7, 1, 8];
let ydone = false;
box.cmp = (a: number, b: number) => {
  if (!ydone) { ydone = true; ys.pop(); ys.pop(); ys.pop(); }
  return a - b;
};
ys.sort(box.cmp);
console.log("census", ys.length, JSON.stringify(ys));

let zdone = false;
const zs: any = [];
class Z {
  v: number;
  constructor(v: number) { this.v = v; }
  toString(): string {
    if (!zdone) { zdone = true; zs.length = 0; }
    return "z" + this.v;
  }
}
zs.push(new Z(3), new Z(1), new Z(2));
zs.sort();
console.log("any-default", zs.length, zs.map((z: Z) => z.v).join(","));
