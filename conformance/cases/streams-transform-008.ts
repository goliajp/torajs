// the writable side errors while transformer.cancel runs (source cancel step 7)
let ctl: any = undefined;
const ts = new TransformStream({
  start(c: any) { ctl = c; },
  cancel(r: any) { console.log("cancel", r); ctl.error("e2"); },
});
const w = ts.writable.getWriter();
setTimeout(() => {
  ts.readable.cancel("r1").then(() => console.log("cancel ok"), (e: any) => console.log("cancel err", e));
  w.closed.catch((e: any) => console.log("writable closed", e));
}, 0);
