// An unannotated array `forEach` callback parameter takes the element
// type, not the parameter type a class `forEach` declares.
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
new Other().forEach((s: string) => { console.log("user", s); });

function src(): number[] {
  return [1, 2, 3];
}
const out: string[] = [];
src().forEach((x) => {
  out.push(typeof x + ":" + (x + 1));
  return ["r" + x];
});
const c = churn(16);
console.log("forEach", out.join(","), c.length);
