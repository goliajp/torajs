// A class declaring `then(cb: (v) => void)` must not make a Promise
// handler's return value ignored: the reaction reads it after the call.
function churn(n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    s = "pad" + i + "-" + s.length;
  }
  return s;
}

class Other {
  then(cb: (v: string) => void): void {
    cb("x");
  }
}
const o = new Other();
o.then((s: string) => { console.log("user", s); });

Promise.resolve(3)
  .then((v: any) => ["a" + v, "b" + churn(4).length])
  .then((x: any) => {
    const c = churn(16);
    console.log("then", x, c.length);
  });
