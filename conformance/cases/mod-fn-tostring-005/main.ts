// A direct eval's text is parsed into the same program as the entry and
// its modules; its byte ranges index that text and may not cut anything
// out of the source text an entry or module function answers
// (§20.2.3.5).
import { mix } from "./lib.ts";

function entry(n: number, label: string): string {
  let out: string = label, i = 0;
  while (i < n) {
    const step: number = i * 3;
    out = out + ":" + step;
    i += 1;
  }
  return out as string;
}

const k = eval("let s = 0; for (let i = 0; i < 4; i++) { s += i * 2; } function inner(a, b) { return a * b + s; } inner(3, 5)");
console.log(k);
console.log(String(mix));
console.log(String(entry));
console.log(mix(3, 4), entry(4, "e"), entry(60, "f").length);
