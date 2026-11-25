// A Promise handler returning an instance of a class that declares
// `then`: the instance is adopted as a thenable.
function churn(n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    s = "pad" + i + "-" + s.length;
  }
  return s;
}

class Later {
  tag = "inst";
  then(res: (v: string) => void): void {
    res("from-then" + churn(2).length);
  }
}
Promise.resolve(1)
  .then((n: number) => new Later())
  .then((v: any) => {
    const c = churn(16);
    console.log("thenable", v, c.length);
  });
