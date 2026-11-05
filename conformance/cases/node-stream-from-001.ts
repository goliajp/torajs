// Readable.from over an array, a generator, an async generator and a
// string, read with `data` events and with `for await`
import { Readable } from "node:stream";

function* gen(): Generator<number, void, unknown> {
  yield 1;
  yield 2;
  yield 3;
}

async function* agen(): AsyncGenerator<string, void, unknown> {
  yield "a";
  await Promise.resolve();
  yield "b";
  yield "c";
}

async function collect(r: Readable): Promise<string> {
  const out: string[] = [];
  for await (const c of r) out.push(String(c));
  return out.join(",");
}

async function main(): Promise<void> {
  console.log("array", await collect(Readable.from(["x", "y", "z"])));
  console.log("gen", await collect(Readable.from(gen())));
  console.log("agen", await collect(Readable.from(agen())));
  console.log("string", await collect(Readable.from("whole string")));
  const r = Readable.from([10, 20, 30]);
  console.log("objectMode", r.readableObjectMode, r.readableHighWaterMark);
  await new Promise<void>((resolve: () => void): void => {
    r.on("data", (n: number): void => {
      console.log("data", n * 2);
    });
    r.on("end", (): void => {
      console.log("end");
    });
    r.on("close", (): void => {
      console.log("close");
      resolve();
    });
  });
  try {
    Readable.from(42 as any);
  } catch (e: any) {
    console.log(e.code);
  }
}

main();
