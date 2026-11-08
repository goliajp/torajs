import { EventEmitter } from "node:events";
function read(query: string): string[] {
  const n: string[] = [];
  const seqs: string[] = query.split("&");
  for (let k = 0; k < seqs.length; k++) n.push(seqs[k]);
  return n;
}
console.log(read("x&y&z").join(","), read("ab&cd").indexOf("cd"));
class Point {
  x = 1;
}
const e = new EventEmitter();
for (const bad of [new Point(), {}, [1, 2], new Map(), new (class {})()] as any[]) {
  try {
    e.on("x", bad);
  } catch (err: any) {
    console.log(err.code, err.message);
  }
}
