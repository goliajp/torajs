// every transformer method is called with the transformer as this
const t: any = {
  tag: "T",
  start(c: any) { console.log("start", this.tag); },
  transform(x: any, c: any) { console.log("transform", this.tag); c.enqueue(x); },
  flush(c: any) { console.log("flush", this.tag); },
};
const ts = new TransformStream(t);
const t2: any = { tag: "U", cancel(r: any) { console.log("cancel", this.tag, r); } };
const ts2 = new TransformStream(t2);
const w = ts.writable.getWriter();
ts.readable.getReader().read().then((v: any) => console.log("read", v.value));
w.write(1);
w.close();
ts2.readable.cancel("why");
