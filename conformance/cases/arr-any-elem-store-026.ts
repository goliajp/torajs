// a Map set whose key and value are spread from a tuple: the value
// slot holds a string that came through any and stays a string
const x: any = JSON.parse('"str"');
const kv: [string, number] = ["j", x];
const m = new Map<string, number>([["a", 1]]);
m.set(...kv);
for (const [k, val] of m) console.log(k, typeof val, val);
console.log(m.size, typeof m.get("j"));
