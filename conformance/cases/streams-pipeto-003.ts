// A destination that errors while piping cancels the source with its
// error and rejects the pipe; with preventCancel the source stays
// readable.
const boom = new Error("sink boom");
const rs1 = new ReadableStream({
  pull(c: any) {
    c.enqueue("x");
  },
  cancel(r: any) {
    console.log("rs1 cancel", r === boom);
  },
});
let n = 0;
const ws1 = new WritableStream({
  write(chunk: any) {
    n++;
    console.log("ws1 write", n);
    if (n === 2) {
      throw boom;
    }
  },
});
rs1.pipeTo(ws1).catch((e: any) => console.log("p1 rejected", e === boom, rs1.locked));
const rs2 = new ReadableStream({
  start(c: any) {
    c.enqueue("y");
  },
  cancel(r: any) {
    console.log("rs2 cancel");
  },
});
const ws2 = new WritableStream({
  start(c: any) {
    return Promise.reject(boom);
  },
});
rs2.pipeTo(ws2, { preventCancel: true }).catch((e: any) => {
  console.log("p2 rejected", e === boom, rs2.locked);
  rs2
    .getReader()
    .read()
    .then((r: any) => console.log("rs2 still readable", r.value));
});
