// pipeTo moves every chunk from a readable to a writable stream in
// order and closes the destination when the source closes; both
// streams are locked while piping and released after. A pull-driven
// source with a zero high-water mark feeds a slow sink one chunk at a
// time.
const rs = new ReadableStream({
  start(c: any) {
    c.enqueue("a");
    c.enqueue("b");
    c.enqueue("c");
    c.close();
  },
});
const got: string[] = [];
const ws = new WritableStream({
  write(chunk: any) {
    got.push(chunk);
  },
  close() {
    console.log("sink close", got.join(","));
  },
});
const p = rs.pipeTo(ws);
console.log("locked", rs.locked, ws.locked);
p.then((v: any) => {
  console.log("resolved", v, rs.locked, ws.locked);
});
let n = 0;
const rs2 = new ReadableStream(
  {
    pull(c: any) {
      n++;
      if (n <= 3) {
        c.enqueue(n);
      } else {
        c.close();
      }
    },
  },
  { highWaterMark: 0 },
);
const ws2 = new WritableStream({
  write(chunk: any) {
    return new Promise((res: any) =>
      setTimeout(() => {
        console.log("slow write", chunk);
        res();
      }, 1),
    );
  },
  close() {
    console.log("ws2 close");
  },
});
rs2.pipeTo(ws2).then(() => console.log("rs2 done", n));
