// An unannotated Array.from callback parameter takes the type the builtin
// passes, not the parameter type a class method of that name declares.
function churn(n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    s = "pad" + i + "-" + s.length;
  }
  return s;
}
function src(): number[] {
  return [1, 2, 3];
}

class Other {
  from(xs: string[], cb: (s: string) => void): void {
    cb(xs[0]);
  }
}
const o = new Other();
o.from(["x"], (s: string) => { console.log("user", s); });

const r = Array.from(src(), (x) => x * 2 + 1);
const c = churn(16);
console.log("from", typeof r[0], r.join(","), c.length);
