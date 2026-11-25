// A class `then` whose callback returns a string must not constrain the
// return type of a builtin Promise handler.
function churn(n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    s = "pad" + i + "-" + s.length;
  }
  return s;
}

class Other {
  then(cb: (v: string) => string): void {
    cb("x");
  }
}
const o = new Other();
o.then((s: string) => { console.log("user", s); return "u"; });

Promise.resolve(3)
  .then((v: any) => ["a" + v, "b" + churn(4).length])
  .then((x: any) => {
    const c = churn(16);
    console.log("then", x, c.length);
  });
