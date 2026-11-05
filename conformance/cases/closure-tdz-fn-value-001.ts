// a write through a closure or an earlier switch clause into a dead
// binding whose value is a function: the write raises (§13.15.2 step
// 1.e, §9.1.1.1.5), and a write whose value is used, once the binding
// is live, answers the function it stored
const out: string[] = [];
const g = (): number => {
  const v = (f = () => 1);
  return v();
};
const h = () => (f = () => 2);
try {
  out.push("g " + g());
} catch (e) {
  out.push("g " + (e instanceof ReferenceError));
}
try {
  const k = h();
  out.push("h " + k());
} catch (e) {
  out.push("h " + (e instanceof ReferenceError));
}
let f = () => 0;
out.push("g " + g());
out.push("h " + h()());
out.push("f " + f());
function sw(n: number): string {
  switch (n) {
    case 0:
      try {
        const v = (q = () => 5);
        return "w " + v();
      } catch (e) {
        return "w " + (e instanceof ReferenceError);
      }
    case 1:
      let q = () => 7;
      const r = (q = () => 8);
      return "q " + q() + r();
  }
  return "none";
}
out.push(sw(0));
out.push(sw(1));
console.log(out.join(", "));
