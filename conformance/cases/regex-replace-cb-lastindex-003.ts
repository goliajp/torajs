// A literal with a compiled matcher, recompiled by its replacer
// mid-replace: the walk keeps the matcher and the capture table it
// began with, so the remaining matches, captures, offsets and named
// groups are the original pattern's.

function manyCaptures(): string {
  const re = /(a)(b)(c)(d)(e)/g;
  let n = 0;
  const out = "abcde-abcde-abcde".replace(re, (m: string, p1: string, p2: string, p3: string, p4: string, p5: string, off: number) => {
    n++;
    if (n === 1) re.compile("x", "g");
    return "<" + m + ":" + p1 + p5 + off + ">";
  });
  return out + " " + n + " " + re.source;
}

function manyCapturesLong(): string {
  const re = /(a)(b)(c)(d)(e)(f)/g;
  let n = 0;
  const keep: RegExp[] = [];
  const out = "abcdefX".repeat(30).replace(re, (m: string) => {
    n++;
    if (n === 1) {
      re.compile("X", "g");
      for (let i = 0; i < 8; i++) keep.push(new RegExp("X" + i, "g"));
    }
    return "<" + m + ">";
  });
  return out.slice(0, 30) + " " + out.length + " " + n;
}

function computedKey(): string {
  const re = /(p)(q)(r)(s)(t)/g;
  const key = process.argv.length > 99 ? "x" : "comp" + "ile";
  let n = 0;
  const out = "pqrstX".repeat(10).replace(re, (m: string) => {
    n++;
    if (n === 1) (re as any)[key]("X", "g");
    return "<" + m + ">";
  });
  return out.slice(0, 24) + " " + out.length + " " + n + " " + re.source;
}

function namedGroups(): string {
  const re = /(?<w>a)(b)/g;
  let n = 0;
  const out = "ab-ab-ab".replace(re, (m: string, p1: string, p2: string, off: number, s: string, g: any) => {
    n++;
    if (n === 1) re.compile("(?<z>b)", "g");
    return "<" + m + p1 + p2 + off + JSON.stringify(g) + ">";
  });
  return out + " " + n + " " + re.source;
}

console.log(manyCaptures());
console.log(manyCapturesLong());
console.log(computedKey());
console.log(namedGroups());
