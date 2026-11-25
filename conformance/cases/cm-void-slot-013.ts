// A builtin class declaring `forEach` must not type an array
// `forEach` callback.
function churn(n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    s = "pad" + i + "-" + s.length;
  }
  return s;
}

const out: string[] = [];
const u = new URLSearchParams("a=1&b=2");
u.forEach((v: string, k: string) => {
  out.push(k + "=" + v);
});
function src(): number[] {
  return [10, 20];
}
src().forEach((v) => {
  out.push(typeof v + ":" + (v + 1));
  return ["r" + v];
});
[30].forEach((v) => {
  out.push(typeof v + ":" + (v + 1));
});
const xs = [1, 2, 3].map((x) => x * 2);
const c = churn(16);
console.log("injected", out.join(","), xs.join(","), c.length);
