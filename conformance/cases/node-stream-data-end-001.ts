// a Readable in flowing mode: `data` for every pushed chunk, then
// `end`, then `close`, each after the synchronous code; `pause` holds
// the chunks back until `resume`
import { Readable } from "node:stream";

const r = new Readable({ objectMode: true, read() {} });
r.on("data", (c: any): void => {
  console.log("data", JSON.stringify(c));
});
r.on("end", (): void => {
  console.log("end", r.readableEnded, r.destroyed);
});
r.on("close", (): void => {
  console.log("close", r.destroyed);
  second();
});
console.log(r.push(1), r.push({ k: "v" }), r.push("three"));
r.push(null);
console.log("sync", r.readableLength, r.readableFlowing, r.readableObjectMode);

function second(): void {
  const s = new Readable({ read() {} });
  s.setEncoding("utf8");
  const seen: string[] = [];
  s.on("data", (c: string): void => {
    seen.push(c);
    if (c === "b") {
      s.pause();
      console.log("paused", s.isPaused(), s.readableFlowing);
      queueMicrotask((): void => {
        console.log("resuming", seen.join(","));
        s.resume();
      });
    }
  });
  s.on("end", (): void => {
    console.log("second end", seen.join(","), s.readableHighWaterMark);
  });
  s.push("a");
  s.push("b");
  s.push("c");
  s.push("");
  s.push("d");
  s.push(null);
  console.log("pushed", s.readableLength);
}
