// join on an untyped array whose elements' toString empties the array:
// the element being converted stays alive and the slots past the new
// length join as empty strings
class Box { x: number; s: string; constructor(x: number) { this.x = x; this.s = "box-" + x + "-" + "y".repeat(24); } }
const keep: Box[] = [];
function churn(): void { for (let k = 0; k < 64; k++) keep.push(new Box(1000 + k)); }
function mkBoxes(n: number): Box[] { const r: Box[] = []; for (let i = 0; i < n; i++) r.push(new Box(i)); return r; }
function mkStrs(n: number): string[] { const r: string[] = []; for (let i = 0; i < n; i++) r.push("str-" + i + "-" + "z".repeat(24)); return r; }
function churnS(): void { for (let k = 0; k < 64; k++) keepS.push("new-" + k + "-" + "q".repeat(24)); }
const keepS: string[] = [];

const arr: any[] = [];
class T { x: number; constructor(x: number) { this.x = x; } toString(): string { arr.length = 0; churn(); return "T" + this.x; } }
for (let i = 0; i < 4; i++) arr.push(new T(i));
console.log(JSON.stringify(arr.join("|")));
console.log("len", arr.length);
