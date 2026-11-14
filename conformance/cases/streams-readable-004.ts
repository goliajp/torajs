// The stream classes as values: typeof, @@toStringTag, instanceof, the
// queuing strategies' attributes, the illegal constructors, the bytes
// type and the BYOB mode, and structuredClone refusing a stream.
const rs = new ReadableStream();
console.log(typeof ReadableStream, Object.prototype.toString.call(rs));
console.log(rs instanceof ReadableStream);
const r = rs.getReader();
console.log(Object.prototype.toString.call(r), r instanceof ReadableStreamDefaultReader);
let ctl: any = null;
new ReadableStream({
  start(c: any) {
    ctl = c;
  },
});
console.log(Object.prototype.toString.call(ctl), ctl instanceof ReadableStreamDefaultController);
try {
  new (ReadableStreamDefaultController as any)();
} catch (e: any) {
  console.log("controller ctor", e instanceof TypeError);
}
const r2 = new ReadableStreamDefaultReader(new ReadableStream());
console.log("reader ctor", typeof r2.read);
try {
  new ReadableStreamDefaultReader(rs);
} catch (e: any) {
  console.log("reader ctor locked", e instanceof TypeError);
}

const count = new CountQueuingStrategy({ highWaterMark: 5 });
console.log(Object.prototype.toString.call(count), count.highWaterMark, count.size("abc"));
const bytes = new ByteLengthQueuingStrategy({ highWaterMark: 16 });
console.log(Object.prototype.toString.call(bytes), bytes.highWaterMark, bytes.size(new Uint8Array(7)));
console.log(count.size === new CountQueuingStrategy({ highWaterMark: 1 }).size);
try {
  new CountQueuingStrategy({} as any);
} catch (e: any) {
  console.log("count no hwm", e instanceof TypeError);
}
try {
  new ReadableStream({}, { highWaterMark: -1 });
} catch (e: any) {
  console.log("negative hwm", e instanceof RangeError);
}
try {
  new ReadableStream({}, { highWaterMark: NaN });
} catch (e: any) {
  console.log("NaN hwm", e instanceof RangeError);
}
try {
  new ReadableStream({ pull: 1 } as any);
} catch (e: any) {
  console.log("pull not callable", e instanceof TypeError);
}
try {
  new ReadableStream({ type: "nope" } as any);
} catch (e: any) {
  console.log("bad type", e instanceof TypeError);
}
try {
  new ReadableStream().getReader({ mode: "nope" } as any);
} catch (e: any) {
  console.log("bad mode", e instanceof TypeError);
}
new ReadableStream({
  start(c: any) {
    try {
      c.enqueue("x");
    } catch (e: any) {
      console.log("negative size enqueue", e instanceof RangeError);
    }
  },
}, { size: () => -1 }).getReader().read().catch((e: any) => console.log("negative size", e instanceof RangeError));
try {
  structuredClone(new ReadableStream());
} catch (e: any) {
  console.log("clone", e.name);
}
