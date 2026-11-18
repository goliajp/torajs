// A replacer that recompiles the regex (Annex B compile) mid-replace
// changes no match of that replace: §22.2.6.11 collects every match
// with the pattern the call began with. The new pattern is one the
// engine searches differently (no DFA, other captures, other
// encodings), and the walk allocates right after the swap so a
// released body would be reused.

const runtime = process.argv.length > 99 ? "zz" : "";

function toNoDfa(): string {
  const re = new RegExp(runtime + "ab", "g");
  let n = 0;
  const keep: RegExp[] = [];
  const out = "xxab".repeat(40).replace(re, (m: string) => {
    n++;
    if (n === 1) {
      re.compile("(a)\\1|b(?=x)", "g");
      for (let i = 0; i < 8; i++) keep.push(new RegExp(runtime + "ab" + i, "g"));
    }
    return "<" + m + ">";
  });
  return out.slice(0, 24) + " " + out.length + " " + n + " " + re.source + " " + keep.length;
}

function toOtherDfa(): string {
  const re = new RegExp(runtime + "ab", "g");
  let n = 0;
  const out = "xxab".repeat(20).replace(re, (m: string) => {
    n++;
    if (n === 1) re.compile("x+a", "g");
    return "<" + m + ">";
  });
  return out.slice(0, 24) + " " + out.length + " " + n;
}

function moreCaptures(): string {
  const re = new RegExp(runtime + "a(b)", "g");
  let n = 0;
  const out = "abab-abab".replace(re, (m: string, p1: string) => {
    n++;
    if (n === 1) re.compile("(a)(b)(c)?", "g");
    return "<" + m + p1 + ">";
  });
  return out + " " + n + " " + re.source;
}

function wideSubject(): string {
  const re = new RegExp(runtime + "a(b)", "g");
  let n = 0;
  const out = "éxab".repeat(6).replace(re, (m: string, p1: string) => {
    n++;
    if (n === 1) re.compile("é", "g");
    return "<" + m + p1 + ">";
  });
  return out + " " + n + " " + re.source;
}

function backrefTarget(): string {
  const re = new RegExp(runtime + "ab", "g");
  let n = 0;
  const keep: RegExp[] = [];
  const out = "ab-ab-aa-ab-ab".replace(re, (m: string) => {
    n++;
    if (n === 1) {
      re.compile("(a)\\1|ab", "g");
      keep.push(new RegExp(runtime + "q", "g"));
    }
    return "<" + m + ">";
  });
  return out + " " + n + " " + re.source;
}

function throwAfterCompile(): string {
  const re = new RegExp(runtime + "a", "g");
  let n = 0;
  let msg = "";
  try {
    "aaaa".replace(re, (m: string) => {
      n++;
      if (n === 1) re.compile("(a)\\1", "g");
      if (n === 2) throw new Error("stop " + re.lastIndex + " " + re.source);
      return m;
    });
  } catch (e: any) {
    msg = e.message;
  }
  return msg + " " + n + " " + "aaaa".replace(re, "-");
}

function anyReplacer(): string {
  const re = new RegExp(runtime + "(?<w>a)(b)", "g");
  let k = 0;
  const out = "ab-ab".replace(re, (...args: any[]) => {
    k++;
    if (k === 1) re.compile("(?<z>b)", "g");
    return "[" + args.length + JSON.stringify(args[args.length - 1]) + "]";
  });
  return out + " " + k;
}

console.log(toNoDfa());
console.log(toOtherDfa());
console.log(moreCaptures());
console.log(wideSubject());
console.log(backrefTarget());
console.log(throwAfterCompile());
console.log(anyReplacer());
