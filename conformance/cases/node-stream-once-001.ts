// a Readable's `once("data")` starts the flow and `once("readable")`
// switches it to paused mode, as `on` does
import { Readable } from "node:stream";

const r = new Readable({ objectMode: true, read() {} });
r.once("data", (c: any): void => {
  console.log("once data", c, r.readableFlowing, r.listenerCount("data"));
});
console.log("after once data", r.readableFlowing);
r.on("end", (): void => {
  console.log("end");
  paused();
});
r.push("a");
r.push("b");
r.push(null);

function paused(): void {
  const p = new Readable({ objectMode: true, read() {} });
  p.once("readable", (): void => {
    const got: any[] = [];
    let c: any;
    while ((c = p.read()) !== null) got.push(c);
    console.log("readable", got.join(","), p.readableFlowing);
  });
  console.log("after once readable", p.readableFlowing);
  p.push(1);
  p.push(2);
}
