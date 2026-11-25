// An unannotated Set forEach callback parameter takes the type the builtin
// passes, not the parameter type a class method of that name declares.
function churn(n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    s = "pad" + i + "-" + s.length;
  }
  return s;
}

class Other {
  forEach(cb: (s: string) => void): void {
    cb("x");
  }
}
const o = new Other();
o.forEach((s: string) => { console.log("user", s); });

function src(): Set<number> {
  return new Set<number>([1, 2, 3]);
}
const out: string[] = [];
src().forEach((v) => {
  out.push(typeof v + ":" + v * 2);
});
const c = churn(16);
console.log("setForEach", out.join(","), c.length);
