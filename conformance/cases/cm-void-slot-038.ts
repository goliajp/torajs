// An unannotated binding of a builtin then result takes the builtin's
// type, not the return type a class method of that name declares.
function churn(n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    s = "pad" + i + "-" + s.length;
  }
  return s;
}

class Other {
  then(cb: (s: string) => void): string {
    cb("x");
    return "k";
  }
}
console.log("user", new Other().then((s: string) => { console.log("user", s); }));
const q = Promise.resolve(3).then((v: number) => [v, v + 1]);
q.then((xs) => {
  const c = churn(16);
  console.log("then", xs.length, xs.join(","), c.length);
});
