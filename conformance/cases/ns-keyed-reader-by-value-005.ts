const names: string[] = Object.getOwnPropertyNames(String.prototype);
let k = "";
for (const n of names) if (n.length === 5 && n[0] === "m") k = n;
const gd = Object.getOwnPropertyDescriptor;
const d: any = gd(String.prototype, k);
const f: any = d.value;
console.log(typeof f === "function" ? f.call("abc", /b/).index : typeof f);
