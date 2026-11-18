// A replace whose regex and subject are bindings the replacer cannot
// rewrite, or temporaries the call owns: nothing extra is held, and
// the replacer allocating as it goes changes no result.

const runtime = process.argv.length > 99 ? "zz" : "";
const fill: string[] = [];

const re = /([a-z]+)=(\d+)/g;
const subject = "ab=1;cd=22;=3;ef4;gh=55;".repeat(4) + runtime;

function constSources(): string {
  return subject.replace(re, (whole: string, k: string, v: string) => {
    fill.push("u".repeat(24) + k);
    return v + ":" + k;
  });
}

function ownedLocals(): string {
  const s = "xy=7;zw=8;".repeat(3) + runtime;
  let r = new RegExp(runtime + "(\\w)(\\w)=", "g");
  return s.replace(r, (m: string, a: string, b: string) => {
    fill.push("v".repeat(24) + a);
    return b + a + "=";
  });
}

function temporaries(): string {
  const r = new RegExp(runtime + "(p)(q)", "g");
  return ("pq=1;".repeat(3) + runtime).replace(r, (m: string, a: string, b: string) => {
    fill.push("w".repeat(24) + b);
    return b + a;
  });
}

function replaceAllConst(): string {
  return subject.replaceAll(re, (whole: string, k: string) => k.toUpperCase());
}

const top = subject.replace(re, (whole: string, k: string, v: string) => k + v);

console.log(constSources());
console.log(ownedLocals());
console.log(temporaries());
console.log(replaceAllConst());
console.log(top);
console.log(fill.length);
