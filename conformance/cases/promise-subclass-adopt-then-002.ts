// order: a subclass promise returned from a handler settles the derived
// promise on the same tick as a plain one would
const log: string[] = [];
class F extends Promise<any> {}
Promise.resolve().then(() => F.resolve("a")).then((v: any) => log.push("sub " + v));
Promise.resolve().then(() => Promise.resolve("b")).then((v: any) => log.push("plain " + v));
Promise.resolve()
  .then(() => log.push("t1"))
  .then(() => log.push("t2"))
  .then(() => log.push("t3"))
  .then(() => log.push("t4"))
  .then(() => log.push("t5"))
  .then(() => console.log(log.join(",")));
