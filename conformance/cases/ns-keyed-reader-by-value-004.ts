const names: string[] = Object.getOwnPropertyNames(String.prototype);
let k = "";
for (const n of names) if (n.length === 5 && n[0] === "m") k = n;
const f: any = (globalThis as any).Reflect.get(String.prototype, k);
console.log(typeof f === "function" ? f.call("abc", /b/).index : typeof f);
