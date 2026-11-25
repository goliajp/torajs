// A class declaring `then` and `catch`: unannotated handlers through
// then, catch and a two-handler then.
class Other {
  then(cb: (v: string) => void): void {
    cb("x");
  }
  catch(cb: (v: string) => void): void {
    cb("y");
  }
}
const o = new Other();
o.then((s) => { console.log("user", s.toUpperCase()); });
o.catch((s) => { console.log("user", s.toUpperCase()); });

Promise.resolve(3)
  .then((v) => v * 2)
  .catch((e) => -1)
  .then((w) => w + 0.5, (e) => 0)
  .then((x) => { console.log("chain", x.toFixed(2), typeof x); });
