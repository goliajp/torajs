// An unannotated flatMap callback parameter takes the type the builtin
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
  flatMap(cb: (s: string) => void): void {
    cb("x");
  }
}
const o = new Other();
o.flatMap((s: string) => { console.log("user", s); });

const r = src().flatMap((x) => [x * 2, typeof x]);
const c = churn(16);
console.log("flatMap", r.join(","), c.length);
