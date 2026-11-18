// A program that recompiles a regex, but never from inside a
// replacer: the swap before and after each replace releases the old
// pattern at once, and allocations shaped like it reuse its memory.

const runtime = process.argv.length > 99 ? "zz" : "";

function aroundTheWalk(): string {
  const re = new RegExp(runtime + "a(b)", "g");
  const keep: RegExp[] = [];
  re.compile("c(d)", "g");
  for (let i = 0; i < 64; i++) keep.push(new RegExp(runtime + "a(b)" + i, "g"));
  const one = "cd-ab-cd".replace(re, (m: string, p1: string) => "<" + m + p1 + ">");
  re.compile("(a)b", "g");
  for (let i = 0; i < 64; i++) keep.push(new RegExp(runtime + "c(d)" + i, "g"));
  const two = "cd-ab-cd".replace(re, (m: string, p1: string) => "[" + m + p1 + "]");
  return one + " " + two + " " + re.source + " " + keep.length;
}

const lit = /e(f)/g;

function literalAround(): string {
  const a = "ef-ef".replace(lit, (m: string, p1: string) => p1 + m);
  lit.compile("f", "g");
  const b = "ef-ef".replace(lit, (m: string) => "<" + m + ">");
  return a + " " + b;
}

console.log(aroundTheWalk());
console.log(literalAround());
