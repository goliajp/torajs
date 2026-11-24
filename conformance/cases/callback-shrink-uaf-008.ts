// Map.forEach whose callback deletes the visited entry, then allocates and
// reads the value it was handed: the value must still be that entry's
class Box { x: number; s: string; constructor(x: number) { this.x = x; this.s = "box-" + x + "-" + "y".repeat(24); } }
const keep: Box[] = [];
function churn(): void { for (let k = 0; k < 64; k++) keep.push(new Box(1000 + k)); }
function mkBoxes(n: number): Box[] { const r: Box[] = []; for (let i = 0; i < n; i++) r.push(new Box(i)); return r; }
function mkStrs(n: number): string[] { const r: string[] = []; for (let i = 0; i < n; i++) r.push("str-" + i + "-" + "z".repeat(24)); return r; }
function churnS(): void { for (let k = 0; k < 64; k++) keepS.push("new-" + k + "-" + "q".repeat(24)); }
const keepS: string[] = [];

const m = new Map<number, Box>();
for (let i = 0; i < 4; i++) m.set(i, new Box(i));
m.forEach((v, k) => { m.delete(k); churn(); console.log(k, v.x, v.s.length); });
console.log("size", m.size);
