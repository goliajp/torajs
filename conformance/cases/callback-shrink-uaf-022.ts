// find on an untyped array whose predicate empties it: the walk follows
// the array as it changes and every value read is the one handed out
class Box { x: number; s: string; constructor(x: number) { this.x = x; this.s = "box-" + x + "-" + "y".repeat(24); } }
const keep: Box[] = [];
function churn(): void { for (let k = 0; k < 64; k++) keep.push(new Box(1000 + k)); }
function mkBoxes(n: number): Box[] { const r: Box[] = []; for (let i = 0; i < n; i++) r.push(new Box(i)); return r; }
function mkStrs(n: number): string[] { const r: string[] = []; for (let i = 0; i < n; i++) r.push("str-" + i + "-" + "z".repeat(24)); return r; }
function churnS(): void { for (let k = 0; k < 64; k++) keepS.push("new-" + k + "-" + "q".repeat(24)); }
const keepS: string[] = [];

const a: any = mkBoxes(5);
const r = a.find((o: any, i: number) => { if (i === 0) { a.length = 0; churn(); } console.log(i, o === undefined ? "undef" : o.x); return false; });
console.log("r", r, a.length);
