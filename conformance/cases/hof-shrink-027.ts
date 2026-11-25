// forEach whose callback comes from an array through a parameter
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
const cbs: Array<(v: string) => void> = [(v) => { arr.length = 1; churn(); seen += v + "|" + v.length + ","; }];
function each(f: (v: string) => void): void { arr.forEach(f); }
each(cbs[0]);
console.log(seen, arr.length);
