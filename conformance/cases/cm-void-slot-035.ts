// An unannotated string replace callback parameter takes the type the builtin
// passes, not the parameter type a class method of that name declares.
function churn(n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    s = "pad" + i + "-" + s.length;
  }
  return s;
}

class Other {
  replace(pat: string, cb: (n: number) => void): void {
    cb(1);
  }
}
const o = new Other();
o.replace("p", (n: number) => { console.log("user", n); });

function src(): string {
  return "a-bb-ccc";
}
const r = src().replace(/[a-c]+/g, (m) => "<" + m.length + m.toUpperCase() + ">");
const c = churn(16);
console.log("replace", r, c.length);
