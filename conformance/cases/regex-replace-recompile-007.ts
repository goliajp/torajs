// a replacer recompiles the regex its replace walks (annex b) through
// Reflect.apply on the prototype method read by a run-time key; every
// match of that replace still comes from the pattern it began with
const runtime = process.argv.length > 99 ? "zz" : "";
const k = ["comp", "ile"].join("");

function walk(): string {
  const re = new RegExp(runtime + "a(b)", "g");
  let n = 0;
  const keep: RegExp[] = [];
  const out = "xxab".repeat(12).replace(re, (m: string, p1: string) => {
    n++;
    if (n === 1) {
      Reflect.apply(Reflect.get(RegExp.prototype, k), re, ["(x)(x)?", "g"]);
      for (let i = 0; i < 8; i++) keep.push(new RegExp(runtime + "q" + i, "g"));
    }
    return "<" + m + p1 + ">";
  });
  return out.slice(0, 30) + " " + out.length + " " + n + " " + re.source + " " + re.flags + " " + keep.length;
}

console.log(walk());
console.log(k.length);
