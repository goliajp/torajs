// Map.groupBy / Object.groupBy whose callback truncates the array it
// groups: the element being grouped stays alive, and the walk stops at
// the new length
class Box {
  x: number;
  s: string;
  constructor(x: number) {
    this.x = x;
    this.s = "box-" + x + "-" + "y".repeat(24);
  }
}
const keep: Box[] = [];
function churn(): void {
  for (let k = 0; k < 64; k++) keep.push(new Box(1000 + k));
}
function mk(n: number): Box[] {
  const r: Box[] = [];
  for (let i = 0; i < n; i++) r.push(new Box(i));
  return r;
}

let boxes = mk(6);
let calls = 0;
const g = Map.groupBy(boxes, (b, i) => {
  calls++;
  if (i === 1) boxes.length = 1;
  churn();
  console.log("map cb", i, b.x, b.s.length);
  return b.x % 2;
});
console.log("map calls", calls, "groups", g.size);
for (const [k, v] of g) console.log(k, v.map((b) => b.x + ":" + b.s.length).join(","));

boxes = mk(6);
calls = 0;
const o = Object.groupBy(boxes, (b, i) => {
  calls++;
  if (i === 2) boxes.length = 0;
  churn();
  console.log("obj cb", i, b.x, b.s.length);
  return b.x % 2 === 0 ? "even" : "odd";
});
console.log("obj calls", calls);
for (const k of Object.keys(o)) console.log(k, (o as any)[k].map((b: Box) => b.x + ":" + b.s.length).join(","));
