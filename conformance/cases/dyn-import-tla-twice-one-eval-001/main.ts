// a second import() issued while the first one's evaluation waits on its
// top-level await: the body runs once, and both promises settle in order
import { log, gate } from "./log.ts";
let p2: any = undefined;
gate.started = (): void => {
  p2 = import("./c.ts").then((ns: any) => {
    log.push("p2 " + ns.v);
    return ns;
  });
  log.push("issued");
  let p: any = Promise.resolve();
  for (let i = 0; i < 20; i++) {
    p = p.then(() => undefined);
  }
  p.then(() => {
    log.push("open");
    gate.open(0);
  });
};
const p1: any = import("./c.ts").then((ns: any) => {
  log.push("p1 " + ns.v);
  return ns;
});
const n1: any = await p1;
const n2: any = await p2;
console.log(n1 === n2, log.join(","));
