// sort whose comparator pushes onto the array being sorted: the walk follows
// the array as it changes and every value read is the one handed out
class Box { x: number; s: string; constructor(x: number) { this.x = x; this.s = "box-" + x + "-" + "y".repeat(24); } }
const keep: Box[] = [];
function churn(): void { for (let k = 0; k < 64; k++) keep.push(new Box(1000 + k)); }
function mkBoxes(n: number): Box[] { const r: Box[] = []; for (let i = 0; i < n; i++) r.push(new Box(i)); return r; }
function mkStrs(n: number): string[] { const r: string[] = []; for (let i = 0; i < n; i++) r.push("str-" + i + "-" + "z".repeat(24)); return r; }
function churnS(): void { for (let k = 0; k < 64; k++) keepS.push("new-" + k + "-" + "q".repeat(24)); }
const keepS: string[] = [];

const xs = mkBoxes(12);
let once = 0;
xs.sort((a, b) => { if (once === 0) { once = 1; for (let k = 0; k < 200; k++) xs.push(new Box(900 + k)); } return b.x - a.x; });
console.log(xs.length, xs.slice(0, 14).map((b) => b.x).join(","));
