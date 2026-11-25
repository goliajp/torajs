// An unannotated array `map` callback parameter takes the element type,
// not the parameter type a class `map` declares.
function churn(n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    s = "pad" + i + "-" + s.length;
  }
  return s;
}

class Other {
  map(cb: (s: string) => void): void {
    cb("x");
  }
}
new Other().map((s: string) => { console.log("user", s); });

function src(): number[] {
  return [1, 2, 3];
}
const r = src().map((x) => typeof x + ":" + (x + 1));
const r2 = [1, 2, 3].map((x) => typeof x + ":" + (x + 2));
console.log("map-lit", r2.join(","));
const c = churn(16);
console.log("map", r.join(","), c.length);
