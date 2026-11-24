// forEach whose callback empties the array and keeps using the element it was handed: the walk follows
// the array as it changes and every value read is the one handed out
class Box { x: number; s: string; constructor(x: number) { this.x = x; this.s = "box-" + x + "-" + "y".repeat(24); } }
const keep: Box[] = [];
function churn(): void { for (let k = 0; k < 64; k++) keep.push(new Box(1000 + k)); }
function mkBoxes(n: number): Box[] { const r: Box[] = []; for (let i = 0; i < n; i++) r.push(new Box(i)); return r; }
function mkStrs(n: number): string[] { const r: string[] = []; for (let i = 0; i < n; i++) r.push("str-" + i + "-" + "z".repeat(24)); return r; }
function churnS(): void { for (let k = 0; k < 64; k++) keepS.push("new-" + k + "-" + "q".repeat(24)); }
const keepS: string[] = [];

const objs = mkBoxes(4);
const seen: Box[] = [];
objs.forEach((o, i) => { seen.push(o); objs.length = 0; churn(); console.log(i, o.x, o.s.length, o === seen[0]); });
console.log("len", objs.length, seen.length, seen[0].x);
