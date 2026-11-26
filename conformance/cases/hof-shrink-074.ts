// for-of whose body grows the source through a parameter alias
const arr: string[] = ["v0", "v1"];
let seen = "";
function grow(a: string[]): void { if (a.length < 4) a.push("g" + a.length); }
function run(xs: string[]): void { for (const v of xs) { grow(arr); seen += v + ","; } }
run(arr);
console.log(seen, arr.length);
