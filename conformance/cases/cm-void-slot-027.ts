// An unannotated findIndex callback parameter takes the type the builtin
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
  findIndex(cb: (s: string) => void): void {
    cb("x");
  }
}
const o = new Other();
o.findIndex((s: string) => { console.log("user", s); });

const r = src().findIndex((x) => x * 2 > 3);
const c = churn(16);
console.log("findIndex", r, c.length);
