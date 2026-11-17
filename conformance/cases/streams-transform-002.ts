// backpressure across a transform stream: the writable side's
// desiredSize, writes waiting until the readable side is read
const ts = new TransformStream(
  { transform(chunk: any, c: any) { console.log("transform", chunk, c.desiredSize); c.enqueue(chunk * 2); c.enqueue(chunk * 3); } },
  { highWaterMark: 2 },
  { highWaterMark: 1 },
);
const w = ts.writable.getWriter();
console.log("w desired", w.desiredSize);
w.write(1).then(() => console.log("write1 done"));
w.write(2).then(() => console.log("write2 done"));
console.log("w desired after", w.desiredSize);
setTimeout(() => {
  console.log("w desired later", w.desiredSize);
  const r = ts.readable.getReader();
  const pull = (n: number): void => {
    if (n === 0) { setTimeout(() => console.log("w desired end", w.desiredSize), 0); return; }
    r.read().then((v: any) => { console.log("read", v.value); pull(n - 1); });
  };
  pull(4);
}, 0);
