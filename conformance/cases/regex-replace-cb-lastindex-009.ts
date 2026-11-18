// A replace whose pattern arrives in an `any` slot from a binding the
// replacer cannot rewrite, over a subject it cannot rewrite either:
// nothing extra is held, and the replacer allocating as it goes
// changes no result.

const runtime = process.argv.length > 99 ? "zz" : "";
const fill: string[] = [];

const re: any = /([a-z]+)=(\d+)/g;
const subject = "ab=1;cd=22;=3;ef4;gh=55;".repeat(4) + runtime;

function constSources(): string {
  return subject.replace(re, (whole: string, k: string, v: string) => {
    fill.push("u".repeat(24) + k);
    return v + ":" + k;
  });
}

function ownedLocals(): string {
  const s = "xy=7;zw=8;".repeat(3) + runtime;
  const r: any = new RegExp(runtime + "(\\w)(\\w)=", "g");
  return s.replace(r, (m: string, a: string, b: string) => {
    fill.push("v".repeat(24) + a);
    return b + a + "=";
  });
}

function replaceAllConst(): string {
  return subject.replaceAll(re, (whole: string, k: string) => k.toUpperCase());
}

function literalNeedle(): string {
  const needle: any = "=3";
  return subject.replace(needle, (m: string) => "<" + m + ">");
}

const top = subject.replace(re, (whole: string, k: string, v: string) => k + v);

console.log(constSources());
console.log(ownedLocals());
console.log(replaceAllConst());
console.log(literalNeedle());
console.log(top);
console.log(fill.length);
