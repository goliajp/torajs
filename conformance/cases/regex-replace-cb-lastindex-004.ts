// A replacer that drops the last binding of the regex or of the
// subject, then allocates enough to reuse their memory: the replace
// holds both for as long as it runs.

const runtime = process.argv.length > 99 ? "zz" : "";

function dropRegex(): string {
  let re: RegExp | null = new RegExp(runtime + "a(b)", "g");
  let n = 0;
  const keep: RegExp[] = [];
  const out = "abb-abb-abb-abb".replace(re, (m: string, p1: string) => {
    n++;
    if (n === 1) {
      re = null;
      for (let i = 0; i < 64; i++) keep.push(new RegExp(runtime + "a(b)" + i, "g"));
    }
    return "<" + m + p1 + ">";
  });
  return out + " " + n + " " + keep.length + " " + (re === null);
}

function dropAnyRegex(): string {
  let re: any = new RegExp(runtime + "ab", "g");
  let n = 0;
  const keep: RegExp[] = [];
  const out = "abb-abb-abb".replace(re, (m: string) => {
    n++;
    if (n === 1) {
      re = 0;
      for (let i = 0; i < 64; i++) keep.push(new RegExp(runtime + "abx" + i, "g"));
    }
    return "<" + m + ">";
  });
  return out + " " + n + " " + keep.length;
}

function dropSubject(): string {
  const re = new RegExp(runtime + "a(b)", "g");
  let s = "ab-".repeat(6) + String(process.argv.length);
  let n = 0;
  const keep: string[] = [];
  const out = s.replace(re, (m: string, p1: string) => {
    n++;
    if (n === 1) {
      s = "";
      for (let i = 0; i < 64; i++) keep.push("zz-".repeat(6) + String(i % 10));
    }
    return "<" + m + p1 + ">";
  });
  return out + " " + n + " " + keep.length + " " + s.length;
}

function dropLiteralBinding(): string {
  let re: RegExp | null = /c(d)/g;
  let n = 0;
  const keep: RegExp[] = [];
  const out = "cdd-cdd-cdd".replace(re, (m: string) => {
    n++;
    if (n === 1) {
      re = null;
      for (let i = 0; i < 64; i++) keep.push(new RegExp(runtime + "c(d)" + i, "g"));
    }
    return "<" + m + ">";
  });
  return out + " " + n + " " + keep.length;
}

console.log(dropRegex());
console.log(dropAnyRegex());
console.log(dropSubject());
console.log(dropLiteralBinding());
