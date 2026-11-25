// A class declaring `catch(cb: (e) => void)` must not make a Promise
// rejection handler's return value ignored.
function churn(n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    s = "pad" + i + "-" + s.length;
  }
  return s;
}

class Other {
  catch(cb: (v: string) => void): void {
    cb("x");
  }
}
const o = new Other();
o.catch((s: string) => { console.log("user", s); });

Promise.reject(new Error("boom"))
  .catch((e: any) => ["c:" + e.message, "d" + churn(3).length])
  .then((x: any) => {
    const c = churn(16);
    console.log("catch", x, c.length);
  });
