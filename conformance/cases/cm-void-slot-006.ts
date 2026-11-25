// A class `then` taking two callbacks: both handlers of a builtin `then`
// return their values to the reaction.
function churn(n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    s = "pad" + i + "-" + s.length;
  }
  return s;
}

class Other {
  then(ok: (v: string) => void, err: (e: string) => void): void {
    ok("x");
    err("y");
  }
}
new Other().then(
  (s: string) => { console.log("user ok", s); },
  (e: string) => { console.log("user err", e); },
);

Promise.resolve(3)
  .then(
    (v: any) => ["ok" + v, "b" + churn(4).length],
    (e: any) => ["err" + e, "c" + churn(4).length],
  )
  .then((x: any) => {
    const c = churn(16);
    console.log("then", x, c.length);
  });
Promise.reject(new Error("boom"))
  .then(
    (v: any) => ["ok" + v, "b" + churn(4).length],
    (e: any) => ["err:" + e.message, "c" + churn(4).length],
  )
  .then((x: any) => {
    const c = churn(16);
    console.log("then2", x, c.length);
  });
