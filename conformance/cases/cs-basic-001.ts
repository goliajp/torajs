// CompressionStream compresses every kind of BufferSource chunk: each
// output chunk is a non-empty Uint8Array (an empty input chunk enqueues
// nothing), closing the stream flushes the rest, and the output starts
// with its format's header.
async function drain(r: ReadableStreamDefaultReader<any>, outs: any[]): Promise<void> {
  for (;;) {
    const a = await r.read();
    if (a.done) {
      return;
    }
    outs.push(a.value);
  }
}

async function compress(format: string, chunks: any[]): Promise<any[]> {
  const cs = new CompressionStream(format as any);
  const w = cs.writable.getWriter();
  const outs: any[] = [];
  const reading = drain(cs.readable.getReader(), outs);
  for (const c of chunks) {
    await w.write(c);
  }
  await w.close();
  await reading;
  return outs;
}

function joined(outs: any[]): Uint8Array {
  let n = 0;
  for (const o of outs) {
    n += o.length;
  }
  const all = new Uint8Array(n);
  let at = 0;
  for (const o of outs) {
    all.set(o, at);
    at += o.length;
  }
  return all;
}

async function main(): Promise<void> {
  const text = new TextEncoder().encode("hello hello hello hello compression streams");
  const buf = new ArrayBuffer(8);
  new Uint8Array(buf).set([1, 2, 3, 4, 5, 6, 7, 8]);
  const chunks: any[] = [
    text,
    new Uint8Array(0),
    new Int16Array([1, -1, 300]),
    new DataView(buf, 2, 4),
    buf,
    text.subarray(6, 11),
    new Float64Array([0.5]),
  ];
  for (const f of ["deflate", "deflate-raw", "gzip"]) {
    const outs = await compress(f, chunks);
    const all = joined(outs);
    console.log(
      f,
      outs.length > 0,
      outs.every((o: any) => o instanceof Uint8Array),
      outs.every((o: any) => o.length > 0),
      all.length > 0,
    );
    if (f === "deflate") {
      console.log("header", all[0].toString(16), all[1].toString(16));
    } else if (f === "gzip") {
      console.log("header", all[0].toString(16), all[1].toString(16), all[2]);
    }
  }
  // only empty chunks: still a whole stream after close
  const empty = joined(await compress("gzip", [new Uint8Array(0), new ArrayBuffer(0)]));
  console.log("empty", empty.length > 0, empty[0].toString(16), empty[1].toString(16));
}
main();
