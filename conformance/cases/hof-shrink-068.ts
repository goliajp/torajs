// array destructuring whose default shortens the source
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
const ys: (string | undefined)[] = [];
ys.push(undefined); for (let i = 1; i < 4; i++) ys.push("w" + i);
function f(): string { ys.length = 0; churn(); return "d"; }
const [p = f(), q, r] = ys;
console.log(p, q, r, ys.length);
