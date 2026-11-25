// An unannotated findLast callback parameter takes the type the builtin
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
  findLast(cb: (s: string) => void): void {
    cb("x");
  }
}
const o = new Other();
o.findLast((s: string) => { console.log("user", s); });

const r = src().findLast((x) => x * 2 < 5);
const c = churn(16);
console.log("findLast", r, c.length);
