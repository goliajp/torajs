// join on a class-typed array whose elements' toString truncates it to
// one element: the element being converted stays alive and the cut slots
// join as empty strings
class Box { x: number; s: string; constructor(x: number) { this.x = x; this.s = "box-" + x + "-" + "y".repeat(24); } }
const keep: Box[] = [];
function churn(): void { for (let k = 0; k < 64; k++) keep.push(new Box(1000 + k)); }
function mkBoxes(n: number): Box[] { const r: Box[] = []; for (let i = 0; i < n; i++) r.push(new Box(i)); return r; }
function mkStrs(n: number): string[] { const r: string[] = []; for (let i = 0; i < n; i++) r.push("str-" + i + "-" + "z".repeat(24)); return r; }
function churnS(): void { for (let k = 0; k < 64; k++) keepS.push("new-" + k + "-" + "q".repeat(24)); }
const keepS: string[] = [];

class T { x: number; constructor(x: number) { this.x = x; } toString(): string { arr.length = 1; churn(); return "T" + this.x; } }
const arr: T[] = [];
for (let i = 0; i < 4; i++) arr.push(new T(i));
console.log(JSON.stringify(arr.join("|")));
console.log("len", arr.length);
