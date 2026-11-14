// pull drives a ReadableStream: the number of pulls before any read
// and the controller's desiredSize follow the high-water mark (0, 1, 3,
// and a size function), and each read pulls again until the source
// closes.
function make(name: string, strategy: any, limit: number): ReadableStream {
  let n = 0;
  return new ReadableStream(
    {
      pull(c: any) {
        n++;
        console.log(name, "pull", n, c.desiredSize);
        if (n <= limit) {
          c.enqueue("x".repeat(n));
        } else {
          c.close();
        }
      },
    },
    strategy,
  );
}
const s0 = make("hwm0", { highWaterMark: 0 }, 2);
const s1 = make("hwm1", undefined, 2);
const s3 = make("hwm3", new CountQueuingStrategy({ highWaterMark: 3 }), 2);
const sz = make("size", { highWaterMark: 4, size: (chunk: any) => chunk.length }, 3);
function drain(name: string, s: ReadableStream): Promise<any> {
  const r = s.getReader();
  const got: any[] = [];
  function step(): Promise<any> {
    return r.read().then((res: any) => {
      if (res.done) {
        console.log(name, "read", got.join(","));
        return undefined;
      }
      got.push(res.value);
      return step();
    });
  }
  return step();
}
setTimeout(() => {
  console.log("--- reads");
  drain("hwm0", s0)
    .then(() => drain("hwm1", s1))
    .then(() => drain("hwm3", s3))
    .then(() => drain("size", sz));
}, 0);
