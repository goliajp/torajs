// Two functions hand each other control in tail position 200k rounds
// deep, one taking two more stack-passed parameters than the other, so
// every call from the narrow one hands more stack arguments than it was
// given. Both are entered only through direct calls passing every
// argument, in tail position and not; a value kept across a non-tail
// call is read after it.
const DEPTH = 200001;

function narrow(
  n: number, a: string, b: string, c: string, d: string, e: string,
  f: string, g: string, h: string, i: string,
): string {
  if (n === 0) {
    let s = "narrow:" + a + b + c + d + e + f + g + h + i;
    s += "|" + i + h + g + f + e + d + c + b + a;
    s += "|" + (a + c + e + g + i).length + (b + d + f + h).length;
    s += "|" + (a < b ? a : b) + (c < d ? c : d) + (e < f ? e : f);
    s += "|" + (g < h ? g : h) + (h < i ? h : i) + (a === i ? "=" : "!");
    return s;
  }
  return wide(n - 1, b, a, c, d, e, f, g, h, i, "j", "k");
}

function wide(
  n: number, a: string, b: string, c: string, d: string, e: string,
  f: string, g: string, h: string, i: string, j: string, k: string,
): string {
  if (n === 0) {
    let s = "wide:" + a + b + c + d + e + f + g + h + i + j + k;
    s += "|" + k + j + b + a + d + c + f + e + h + g + i;
    s += "|" + (a + b + c).length + (d + e + f).length + (g + h + i + j + k).length;
    s += "|" + (a > b ? a : b) + (c > d ? c : d) + (e > f ? e : f);
    s += "|" + (g > h ? g : h) + (j > k ? j : k) + (b === k ? "=" : "!");
    return s;
  }
  return narrow(n - 1, a, b, c, d, e, f, g, i, h);
}

function twice(n: number, tag: string): string {
  const first = wide(n, tag, "b", "c", "d", "e", "f", "g", "h", "i", "j", "k");
  const kept = tag + n;
  const second = wide(n + 1, "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11");
  return kept + "/" + first.length + "/" + first + "/" + second;
}

console.log(narrow(DEPTH, "a", "b", "c", "d", "e", "f", "g", "h", "i"));
console.log(wide(DEPTH, "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k"));
let out = "";
for (let r = 0; r < 4; r++) {
  const w = wide(r, "x" + r, "b", "c", "d", "e", "f", "g", "h", "i", "j", "k");
  out += r + ":" + w.length + ";";
}
console.log(out);
console.log(twice(3, "t"));
console.log(twice(DEPTH, "deep"));
