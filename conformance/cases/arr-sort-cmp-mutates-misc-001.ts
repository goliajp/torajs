// Bool elements, a named function comparator over an array with a
// hole, a default compare whose toString pops, and the any lane.
let bs: boolean[] = [true, false, true, false, true];
let done = false;
bs.sort((x: boolean, y: boolean): number => {
  if (!done) { done = true; bs.pop(); bs.pop(); }
  return Number(x) - Number(y);
});
console.log("bool", bs.length, JSON.stringify(bs));

let hs: number[] = [3, 9, 1, 7];
delete hs[1];
let hdone = false;
function byNum(x: number, y: number): number {
  if (!hdone) { hdone = true; hs.pop(); }
  return x - y;
}
hs.sort(byNum);
console.log("hole-fnsig", hs.length, 0 in hs, 1 in hs, 2 in hs, 3 in hs, hs[0], hs[1]);

let tdone = false;
class T {
  v: number;
  constructor(v: number) { this.v = v; }
  toString(): string {
    if (!tdone) { tdone = true; ts.pop(); ts.pop(); }
    return "t" + this.v;
  }
}
let ts: T[] = [new T(5), new T(3), new T(8), new T(1)];
ts.sort();
console.log("tostring", ts.length, ts.map((t) => t.v).join(","));

const an: any = [58, 13, 97, 41, 2, 76, 30, 64];
let adone = false;
an.sort((x: any, y: any) => {
  if (!adone) { adone = true; an.pop(); an.pop(); an.pop(); }
  return x - y;
});
console.log("any-pop", an.length, JSON.stringify(an));

const ao: any = [{ id: 5 }, { id: 2 }, { id: 9 }, { id: 1 }];
adone = false;
ao.sort((x: any, y: any) => {
  if (!adone) { adone = true; ao.length = 0; ao.push({ id: 100 }); }
  return x.id - y.id;
});
console.log("any-obj", ao.length, JSON.stringify(ao));

interface Q { id: number }
const tq: Q[] = [{ id: 4 }, { id: 2 }, { id: 3 }, { id: 1 }];
const viaAny: any = tq;
adone = false;
viaAny.sort((x: any, y: any) => {
  if (!adone) { adone = true; tq.pop(); tq.pop(); }
  return x.id - y.id;
});
console.log("typed-via-any", tq.length, JSON.stringify(tq));

let ss: string[] = ["d", "b", "e", "a", "c"];
delete ss[2];
let sdone = false;
ss.sort((x: string, y: string): number => {
  if (!sdone) { sdone = true; ss.push("z"); }
  return x < y ? -1 : 1;
});
console.log("str-holes", ss.length, JSON.stringify(ss), 4 in ss, 5 in ss);
