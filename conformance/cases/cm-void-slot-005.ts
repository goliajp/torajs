// A base class and a subclass both declaring `then`: a Promise handler
// still returns its value to the reaction.
function churn(n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    s = "pad" + i + "-" + s.length;
  }
  return s;
}

class A {
  then(cb: (v: string) => void): void {
    cb("a");
  }
}
class B extends A {
  then(cb: (v: string) => void): void {
    cb("b");
  }
}
const o: A = new B();
o.then((s: string) => { console.log("user", s); });

Promise.resolve(3)
  .then((v: any) => ["a" + v, "b" + churn(4).length])
  .then((x: any) => {
    const c = churn(16);
    console.log("then", x, c.length);
  });
