// node:stream/promises: `pipeline` resolves once the last stream has
// finished and rejects with the first error; the default export of
// node:stream carries the classes
import { pipeline, finished } from "node:stream/promises";
import stream from "node:stream";
import * as ns from "stream";

async function main(): Promise<void> {
  const parts: string[] = [];
  await pipeline(
    stream.Readable.from(["p", "q"]),
    new stream.Transform({
      objectMode: true,
      transform(c: any, e: any, cb: (err?: any, data?: any) => void): void {
        cb(null, c + c);
      },
    }),
    new ns.Writable({
      objectMode: true,
      write(c: any, e: any, cb: (err?: any) => void): void {
        parts.push(c);
        cb();
      },
    }),
  );
  console.log("resolved", parts.join(""));
  try {
    await pipeline(
      ns.Readable.from([1, 2]),
      new ns.Writable({
        objectMode: true,
        write(c: any, e: any, cb: (err?: any) => void): void {
          cb(new Error("refused " + c));
        },
      }),
    );
  } catch (e: any) {
    console.log("rejected", e.message);
  }
  const r = ns.Readable.from(["z"]);
  r.resume();
  await finished(r);
  console.log("finished", r.readableEnded);
  console.log(typeof stream.pipeline, typeof ns.promises.pipeline, stream.Stream === ns.Stream);
  console.log(new ns.PassThrough() instanceof stream.Readable, new ns.Readable() instanceof ns.Stream);
}

main();
