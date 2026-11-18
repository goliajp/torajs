// The subject or the regex of a replace comes from a place its
// replacer can rewrite: a parameter whose argument binding the
// replacer clears, a property, an array element, a captured let. The
// replacer drops that last reference and allocates enough to reuse
// the memory; the replace holds what it walks for as long as it runs.

const runtime = process.argv.length > 99 ? "zz" : "";

let g = "ab-".repeat(8) + runtime;
const fill: string[] = [];

function viaParam(s: string): string {
  let n = 0;
  return s.replace(/a(b)/g, (m: string, p1: string) => {
    n++;
    if (n === 1) {
      g = "";
      for (let i = 0; i < 64; i++) fill.push("q".repeat(24) + i);
    }
    return "<" + m + p1 + ">";
  });
}

let gre: RegExp = new RegExp(runtime + "c(d)", "g");

function viaParamRegex(re: RegExp): string {
  let n = 0;
  const keep: RegExp[] = [];
  return "cd-cd-cd-cd".replace(re, (m: string, p1: string) => {
    n++;
    if (n === 1) {
      gre = new RegExp("z", "g");
      for (let i = 0; i < 64; i++) keep.push(new RegExp(runtime + "c(d)" + i, "g"));
    }
    return "[" + m + p1 + "]";
  });
}

function viaProperty(): string {
  const o = { s: "ef-".repeat(8) + runtime, re: new RegExp(runtime + "e(f)", "g") };
  let n = 0;
  const keep: RegExp[] = [];
  const out = o.s.replace(o.re, (m: string, p1: string) => {
    n++;
    if (n === 1) {
      o.s = "";
      o.re = new RegExp("z", "g");
      for (let i = 0; i < 64; i++) keep.push(new RegExp(runtime + "e(f)" + i, "g"));
      for (let i = 0; i < 64; i++) fill.push("r".repeat(24) + i);
    }
    return "{" + m + p1 + "}";
  });
  return out + " " + n;
}

function viaElement(): string {
  const xs: string[] = ["gh-".repeat(8) + runtime];
  let n = 0;
  const out = xs[0].replace(/g(h)/g, (m: string, p1: string) => {
    n++;
    if (n === 1) {
      xs[0] = "";
      for (let i = 0; i < 64; i++) fill.push("s".repeat(24) + i);
    }
    return "(" + m + p1 + ")";
  });
  return out + " " + n;
}

function viaCapture(): string {
  let s = "ij-".repeat(8) + runtime;
  let re: RegExp = new RegExp(runtime + "i(j)", "g");
  let n = 0;
  const keep: RegExp[] = [];
  const out = s.replace(re, (m: string, p1: string) => {
    n++;
    if (n === 1) {
      s = "";
      re = new RegExp("z", "g");
      for (let i = 0; i < 64; i++) keep.push(new RegExp(runtime + "i(j)" + i, "g"));
      for (let i = 0; i < 64; i++) fill.push("t".repeat(24) + i);
    }
    return "<" + m + p1 + ">";
  });
  return out + " " + n + " " + s.length + " " + re.source;
}

console.log(viaParam(g), g.length);
console.log(viaParamRegex(gre), gre.source);
console.log(viaProperty());
console.log(viaElement());
console.log(viaCapture());
console.log(fill.length);
