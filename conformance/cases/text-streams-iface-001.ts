// The IDL face of TextEncoderStream and TextDecoderStream: typeof, the
// prototype's enumerable members in IDL order, @@toStringTag, length,
// the brand check, a call without new, structuredClone, the readable
// side's identity and lock. Setting a stream up reads no transformer, so
// neither a polluted Object.prototype nor a patched controller enqueue
// is observed.
console.log(typeof TextEncoderStream, typeof TextDecoderStream);
console.log(
  Object.keys(TextEncoderStream.prototype).join(","),
  "/",
  Object.keys(TextDecoderStream.prototype).join(","),
);
console.log(
  Object.prototype.toString.call(new TextEncoderStream()),
  Object.prototype.toString.call(new TextDecoderStream()),
);
console.log(TextEncoderStream.length, TextDecoderStream.length, TextEncoderStream.name);
try {
  const g: any = Object.getOwnPropertyDescriptor(TextDecoderStream.prototype, "readable");
  g.get.call({});
  console.log("brand ok");
} catch (e) {
  console.log("brand", (e as any).name);
}
try {
  const g: any = Object.getOwnPropertyDescriptor(TextEncoderStream.prototype, "encoding");
  g.get.call({});
  console.log("brand ok");
} catch (e) {
  console.log("brand", (e as any).name);
}
try {
  (TextEncoderStream as any)();
  console.log("call ok");
} catch (e) {
  console.log("call", (e as any).name);
}
try {
  (TextDecoderStream as any)();
  console.log("call ok");
} catch (e) {
  console.log("call", (e as any).name);
}
for (const v of [new TextEncoderStream(), new TextDecoderStream()]) {
  try {
    structuredClone(v);
    console.log("clone ok");
  } catch (e) {
    console.log("clone", (e as any).name);
  }
}
const t = new TextDecoderStream();
console.log("same", t.readable === t.readable, t.writable === t.writable);
t.readable.getReader();
console.log("locked", t.readable.locked, t.writable.locked);

async function polluted(): Promise<void> {
  const log: string[] = [];
  const op: any = Object.prototype;
  op.start = (): void => {
    log.push("polluted start");
  };
  op.flush = (): void => {
    log.push("polluted flush");
  };
  op.readableType = "bytes";
  const ctl: any = TransformStreamDefaultController;
  const orig = ctl.prototype.enqueue;
  ctl.prototype.enqueue = function (this: any, c: any): void {
    log.push("patched enqueue");
    orig.call(this, c);
  };
  const e = new TextEncoderStream();
  const ew = e.writable.getWriter();
  const er = e.readable.getReader();
  ew.write("x\uD83D");
  ew.close();
  for (;;) {
    const a = await er.read();
    if (a.done) {
      break;
    }
    log.push("enc " + a.value.length);
  }
  const d = new TextDecoderStream();
  const dw = d.writable.getWriter();
  const dr = d.readable.getReader();
  dw.write(new Uint8Array([0x61, 0xe2]));
  dw.close();
  for (;;) {
    const a = await dr.read();
    if (a.done) {
      break;
    }
    log.push("dec " + a.value.length);
  }
  delete op.start;
  delete op.flush;
  delete op.readableType;
  ctl.prototype.enqueue = orig;
  console.log(log.join(" | "));
}
polluted();
