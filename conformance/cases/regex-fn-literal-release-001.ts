// A regex literal in a function body is built on each call and
// released when the call returns; a thousand calls of each method
// must still see a fresh object every time.

function testIt(s: string): boolean {
  const r = /ab+c/;
  return r.test(s);
}

function execIt(s: string): string {
  const r = /a(b+)c/g;
  const m = r.exec(s);
  return m === null ? "-" : m[1] + ":" + r.lastIndex;
}

function replaceIt(s: string): string {
  return s.replace(/b+/g, "_");
}

function inlineTestG(s: string): boolean {
  return /b/g.test(s);
}

function early(s: string): number {
  if (s.length === 0) return -1;
  return s.search(/c/);
}

let hits = 0;
let last = "";
let rep = "";
let g = 0;
let e = 0;
for (let i = 0; i < 1000; i = i + 1) {
  if (testIt("xabbbc")) hits = hits + 1;
  last = execIt("zzabbcabc");
  rep = replaceIt("abbcabc");
  if (inlineTestG("abc")) g = g + 1;
  e = e + early(i % 2 === 0 ? "" : "abc");
}
console.log(hits, last, rep, g, e);
