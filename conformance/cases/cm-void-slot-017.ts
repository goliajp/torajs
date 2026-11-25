// A class declaring `then`: every unannotated handler of a Promise
// chain still takes the value the previous step settles.
class Other {
  then(cb: (v: string) => void): void {
    cb("x");
  }
}
const o = new Other();
o.then((s) => { console.log("user", s.toUpperCase()); });

Promise.resolve(3)
  .then((v) => v + 1)
  .then((w) => "n" + w.toFixed(1))
  .then((s) => s.toUpperCase() + s.length)
  .then((t) => { console.log("chain", t, typeof t); });
