// A replacer that reads, writes or advances the regex's lastIndex
// changes no match of the replace it runs in: every match is found
// before the first replacer call (§22.2.6.11 steps 10-14).

function ctorWriteZero(): string {
  const re = new RegExp("a(b)", "g");
  let k = 0;
  const out = "abab-abab".replace(re, (m: string) => { k++; re.lastIndex = 0; return "[" + m + "]"; });
  return out + " " + k + " " + re.lastIndex;
}

function literalWriteZero(): string {
  const re = /a(b)/g;
  let k = 0;
  const out = "abab-abab".replace(re, (m: string) => { k++; re.lastIndex = 0; return "[" + m + "]"; });
  return out + " " + k + " " + re.lastIndex;
}

function viaParam(re: RegExp): string {
  let k = 0;
  const out = "abab-abab".replace(re, (m: string) => { k++; re.lastIndex = 0; return "[" + m + "]"; });
  return out + " " + k + " " + re.lastIndex;
}

function stickyForms(): string {
  const gy = /a(b)/gy;
  let k = 0;
  const out = "abab-abab".replace(gy, (m: string) => { k++; gy.lastIndex = 0; return "[" + m + "]"; });
  const y = /a(b)/y;
  y.lastIndex = 2;
  let k2 = 0;
  const out2 = "abab-abab".replace(y, (m: string) => { k2++; const before = y.lastIndex; y.lastIndex = 0; return "[" + m + before + "]"; });
  return out + " " + k + " " + gy.lastIndex + " | " + out2 + " " + k2 + " " + y.lastIndex;
}

function plainReadsAndWrites(): string {
  const re = /a(b)/;
  re.lastIndex = 3;
  let k = 0;
  const out = "abab-abab".replace(re, (m: string) => { k++; const li = re.lastIndex; re.lastIndex = 7; return "[" + m + li + "]"; });
  return out + " " + k + " " + re.lastIndex;
}

function writeLarge(): string {
  const re = new RegExp("a(b)", "g");
  const seen: number[] = [];
  const out = "abab-abab".replace(re, (m: string) => { seen.push(re.lastIndex); re.lastIndex = 1000000; return "[" + m + "]"; });
  return out + " " + re.lastIndex + " " + seen.join(",");
}

function execAndTestInside(): string {
  const re = new RegExp("a(b)", "g");
  const ex: string[] = [];
  const out = "abab-abab".replace(re, (m: string) => { const r = re.exec("xxab"); ex.push(String(r ? r.index : -1) + "/" + re.lastIndex); return "[" + m + "]"; });
  const re2 = /c(d)/g;
  const ts: string[] = [];
  const out2 = "cdcd-cdcd".replace(re2, (m: string) => { ts.push(String(re2.test("cd cd")) + re2.lastIndex); return "{" + m + "}"; });
  return out + " " + ex.join(",") + " | " + out2 + " " + re2.lastIndex + " " + ts.join(",");
}

function replaceAllWrites(): string {
  const re = new RegExp("a(b)", "g");
  const out = "abab-abab".replaceAll(re, (m: string) => { re.lastIndex = 0; return "[" + m + "]"; });
  const re2 = /c(d)/g;
  const out2 = "cdcd-cdcd".replaceAll(re2, (m: string, p1: string) => { re2.lastIndex = 5; return "<" + p1 + ">"; });
  return out + " " + re.lastIndex + " | " + out2 + " " + re2.lastIndex;
}

function splitAndMatchAll(): string {
  const sep = new RegExp("-", "g");
  sep.lastIndex = 3;
  const parts = "a-b-c".split(sep).join("|") + " " + sep.lastIndex;
  const re = new RegExp("a(b)", "g");
  const seen: string[] = [];
  for (const m of "abab-abab".matchAll(re)) { seen.push(m[0] + "@" + m.index); re.lastIndex = 0; }
  return parts + " | " + seen.join(",") + " " + re.lastIndex;
}

function emptyMatches(): string {
  const re = new RegExp("(?:)", "g");
  let k = 0;
  const out = "abc".replace(re, () => { k++; re.lastIndex = 0; return "."; });
  return out + " " + k + " " + re.lastIndex;
}

console.log(ctorWriteZero());
console.log(literalWriteZero());
console.log(viaParam(/a(b)/g));
console.log(viaParam(new RegExp("a(b)", "g")));
console.log(stickyForms());
console.log(plainReadsAndWrites());
console.log(writeLarge());
console.log(execAndTestInside());
console.log(replaceAllWrites());
console.log(splitAndMatchAll());
console.log(emptyMatches());
