// A top-level binding initialized with `Object.fromEntries(es)` or
// `await Bun.file(p).json()` that a function body reads is a data
// global: the declaration stores the value into the global's slot.

import { writeFile, unlink } from "fs/promises";

type Pair = { a: number; b: number };
const es: [string, number][] = [
  ["a", 1],
  ["b", 2],
];
const pair: Pair = Object.fromEntries(es);

const path = "/tmp/torajs-global-json-init-004.json";
await writeFile(path, '{"k":"z","n":2}');
const cfg: { k: string; n: number } = await Bun.file(path).json();
const raw: any = await Bun.file(path).json();

function read() {
  return [pair.a + pair.b, cfg.k + cfg.n, raw.k];
}

console.log(read());
console.log(pair.a, cfg.n, raw.n);
await unlink(path);
