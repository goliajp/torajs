// A top-level `number` binding initialized by `await Bun.file(p).json()`
// holds the fraction the file spells, whether only the top level reads
// it or a function body does too; so do the number faces of an array
// or object binding a function body reads.

import { writeFile, unlink } from "fs/promises";

const path = "/tmp/torajs-global-json-init-005.json";
await writeFile(path, "2.5");
const n: number = await Bun.file(path).json();
console.log(n);

const m: number = await Bun.file(path).json();
function twice() {
  return m * 2;
}
console.log(twice(), m + 1);

await writeFile(path, "[1.5,2]");
const a: number[] = await Bun.file(path).json();
await writeFile(path, '{"x":1.5}');
const o: { x: number } = await Bun.file(path).json();
function sum() {
  return a[0] + a[1] + o.x;
}
console.log(sum(), a.length, o.x);
await unlink(path);
