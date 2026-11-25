// An unannotated reduce callback parameter takes the type the builtin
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
  reduce(cb: (acc: string, x: string) => void, init: string): void {
    cb(init, "x");
  }
}
const o = new Other();
o.reduce((a: string, x: string) => { console.log("user", a, x); }, "i");

const r = src().reduce((acc, x) => acc + x * 2, 0);
const c = churn(16);
console.log("reduce", typeof r, r, c.length);
