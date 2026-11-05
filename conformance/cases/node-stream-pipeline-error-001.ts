// an error in one stage of a pipeline reaches the callback, and every
// stream of the pipeline ends up destroyed
import { Readable, Writable, Transform, pipeline } from "node:stream";

function run(failAt: string, next: () => void): void {
  const src = new Readable({
    objectMode: true,
    read(): void {},
  });
  const stage = new Transform({
    objectMode: true,
    transform(chunk: any, enc: any, cb: (err?: any, data?: any) => void): void {
      if (failAt === "transform" && chunk === 2) cb(new Error("bad chunk " + chunk));
      else cb(null, chunk * 10);
    },
  });
  const seen: number[] = [];
  const sink = new Writable({
    objectMode: true,
    write(chunk: any, enc: any, cb: (err?: any) => void): void {
      seen.push(chunk);
      if (failAt === "sink" && chunk === 30) cb(new Error("sink full"));
      else cb();
    },
  });
  for (const [name, s] of [["src", src], ["stage", stage], ["sink", sink]] as [string, any][]) {
    s.on("close", (): void => {
      console.log(failAt, name, "close");
    });
  }
  pipeline(src, stage, sink, (err: any): void => {
    console.log(failAt, "callback", err === undefined ? "ok" : err.message);
    console.log(failAt, "seen", seen.join(","));
    console.log(failAt, "destroyed", src.destroyed, stage.destroyed, sink.destroyed);
    next();
  });
  src.push(1);
  src.push(2);
  src.push(3);
  if (failAt === "source") src.destroy(new Error("source broke"));
  else src.push(null);
}

run("transform", (): void => {
  run("sink", (): void => {
    run("source", (): void => {
      console.log("all done");
    });
  });
});
