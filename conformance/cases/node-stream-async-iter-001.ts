// `for await` over a Readable: chunks pushed from `read()` and from
// later microtasks, `break` destroys the stream, and an error thrown
// by `destroy(err)` rejects the loop
import { Readable } from "node:stream";

class Counter extends Readable {
  private i = 0;
  private limit: number;
  constructor(limit: number) {
    super({ objectMode: true });
    this.limit = limit;
  }
  _read(): void {
    const i = ++this.i;
    if (i > this.limit) this.push(null);
    else if (i % 2 === 0) queueMicrotask((): void => {
      this.push("n" + i);
    });
    else this.push("n" + i);
  }
}

function counter(limit: number): Readable {
  return new Counter(limit);
}

async function main(): Promise<void> {
  const got: string[] = [];
  for await (const c of counter(5)) got.push(c);
  console.log("all", got.join(" "));

  const r = counter(100);
  let n = 0;
  for await (const c of r) {
    n++;
    if (n === 3) break;
  }
  console.log("broke at", n, r.destroyed);

  const bad = new Readable({ objectMode: true, read() {} });
  bad.push("x");
  queueMicrotask((): void => {
    bad.destroy(new Error("boom"));
  });
  try {
    for await (const c of bad) console.log("got", c);
    console.log("not reached");
  } catch (e: any) {
    console.log("caught", e.message, bad.destroyed);
  }

  const text = new Readable({ read() {} });
  text.setEncoding("utf8");
  text.push("hello ");
  text.push("world");
  text.push(null);
  let all = "";
  for await (const c of text) all += c;
  console.log("text", JSON.stringify(all));
}

main().then((): void => {
  console.log("done");
});
