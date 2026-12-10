// a fresh object or array bound to a local and passed as JSON.parse's third argument
// stays alive and unchanged after the call
function objs(n: number): number {
  let bad = 0;
  for (let i = 0; i < n; i++) {
    const t = { a: i, s: "k" + String(i) + "_obj" };
    JSON.parse("1", undefined, t);
    const o0 = { a: -1, s: "z" + String(i + 7) + "_xxx" };
    const o1 = { a: -2, s: "y" + String(i + 9) + "_yyy" };
    if (t.a !== i || t.s !== "k" + String(i) + "_obj") bad = bad + 1;
    if (o0.a + o1.a !== -3) bad = bad + 1000;
  }
  return bad;
}
function arrs(n: number): number {
  let bad = 0;
  for (let i = 0; i < n; i++) {
    const t = [i, i + 1, i + 2, i + 3];
    JSON.parse("1", (k, v) => v, t);
    const o0 = [-1, -2, -3, -4];
    if (t.length !== 4 || t[0] !== i || t[3] !== i + 3) bad = bad + 1;
    if (o0[0] !== -1) bad = bad + 1000;
  }
  return bad;
}
console.log("objs bad", objs(2000));
console.log("arrs bad", arrs(2000));
