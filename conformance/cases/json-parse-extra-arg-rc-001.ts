// a runtime-built string bound to a local and passed as JSON.parse's third argument
// stays alive and unchanged after the call
function run(n: number): number {
  let bad = 0;
  let sum = 0;
  for (let i = 0; i < n; i++) {
    const t = "T" + String(1000000 + i) + "_abcdefghijklmnopqrstuvwxyz";
    sum = sum + JSON.parse("1", undefined, t);
    const u = "T" + String(1000000 + i) + "_abcdefghijklmnopqrstuvwxyz";
    const r = JSON.parse("[1,2]", (k, v) => v, u);
    sum = sum + r.length;
    const o0 = "Q" + String(2000000 + i) + "_ZYXWVUTSRQPONMLKJIHGFEDCBA";
    const o1 = "R" + String(3000000 + i) + "_ZYXWVUTSRQPONMLKJIHGFEDCBA";
    const want = "T" + String(1000000 + i) + "_abcdefghijklmnopqrstuvwxyz";
    if (t !== want || u !== want || t.charAt(30) !== "v") bad = bad + 1;
    if (o0.length + o1.length !== 70) bad = bad + 1000;
  }
  console.log("sum", sum);
  return bad;
}
console.log("bad", run(2000));
