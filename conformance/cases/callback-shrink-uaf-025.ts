// default sort whose elements' toString shortens the array: the walk follows
// the array as it changes and every value read is the one handed out
class Box { x: number; s: string; constructor(x: number) { this.x = x; this.s = "box-" + x + "-" + "y".repeat(24); } }
const keep: Box[] = [];
function churn(): void { for (let k = 0; k < 64; k++) keep.push(new Box(1000 + k)); }
function mkBoxes(n: number): Box[] { const r: Box[] = []; for (let i = 0; i < n; i++) r.push(new Box(i)); return r; }
function mkStrs(n: number): string[] { const r: string[] = []; for (let i = 0; i < n; i++) r.push("str-" + i + "-" + "z".repeat(24)); return r; }
function churnS(): void { for (let k = 0; k < 64; k++) keepS.push("new-" + k + "-" + "q".repeat(24)); }
const keepS: string[] = [];

class T { x: number; constructor(x: number) { this.x = x; } toString(): string { if (arr.length < 50) { for (let k = 0; k < 100; k++) arr.push(new T(100 + k)); } return "T" + this.x; } }
const arr: T[] = [];
for (let i = 0; i < 12; i++) arr.push(new T(11 - i));
arr.sort();
console.log(arr.length, arr.slice(0, 12).map((t) => t.x).join(","));
