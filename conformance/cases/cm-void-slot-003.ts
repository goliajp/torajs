// A class declaring `flatMap(cb: (x) => void)` must not make the builtin
// flatMap ignore what its callback returns.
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
  flatMap(cb: (x: number) => void): void {
    cb(7);
  }
}
const o = new Other();
o.flatMap((x: number) => { console.log("user", x); });

const r = src().flatMap((x: number) => ["f" + x, "g" + churn(x).length]);
const c = churn(16);
console.log("flatMap", r.join(","), r.length, c.length);
