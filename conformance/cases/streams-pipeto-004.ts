// preventClose leaves the destination open after the source closes; a
// locked source or destination, or a destination that is no
// WritableStream, rejects the pipe with a TypeError; a destination
// already closed cancels the source. A signal that is no AbortSignal
// rejects the pipe with a TypeError.
const rs1 = new ReadableStream({
  start(c: any) {
    c.enqueue(1);
    c.close();
  },
});
const ws1 = new WritableStream({
  write(x: any) {
    console.log("ws1 write", x);
  },
  close() {
    console.log("ws1 close");
  },
});
rs1.pipeTo(ws1, { preventClose: true }).then(() => {
  console.log("p1 done", ws1.locked);
  const w = ws1.getWriter();
  w.write(2)
    .then(() => w.close())
    .then(() => console.log("ws1 closed by hand"));
});
const rs2 = new ReadableStream();
const ws2 = new WritableStream();
rs2.getReader();
rs2.pipeTo(ws2).catch((e: any) => console.log("locked source", e instanceof TypeError, ws2.locked));
const rs3 = new ReadableStream();
const ws3 = new WritableStream();
ws3.getWriter();
rs3.pipeTo(ws3).catch((e: any) => console.log("locked dest", e instanceof TypeError, rs3.locked));
rs3.pipeTo({} as any).catch((e: any) => console.log("not a stream", e instanceof TypeError));
const ws4 = new WritableStream();
const rs4 = new ReadableStream({
  cancel(r: any) {
    console.log("rs4 cancel", r instanceof TypeError);
  },
});
ws4.close().then(() => {
  rs4.pipeTo(ws4).catch((e: any) => console.log("p4 rejected", e instanceof TypeError));
});
new ReadableStream()
  .pipeTo(new WritableStream(), { signal: {} as any })
  .catch((e: any) => console.log("bad signal", e instanceof TypeError));
