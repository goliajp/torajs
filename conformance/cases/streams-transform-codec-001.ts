// A program's own TransformStream that encodes and decodes through
// TextEncoder and TextDecoder with literal labels.
async function main(): Promise<void> {
  const enc = new TextEncoder();
  const dec = new TextDecoder("utf-8");
  const latin = new TextDecoder("latin1");
  const up = new TransformStream<string, Uint8Array>({
    transform(chunk: string, c: TransformStreamDefaultController<Uint8Array>): void {
      c.enqueue(enc.encode(chunk.toUpperCase()));
    },
  });
  const down = new TransformStream<Uint8Array, string>({
    transform(chunk: Uint8Array, c: TransformStreamDefaultController<string>): void {
      c.enqueue(dec.decode(chunk, { stream: true }) + "/" + latin.decode(chunk));
    },
    flush(c: TransformStreamDefaultController<string>): void {
      c.enqueue("end" + dec.decode());
    },
  });
  const w = up.writable.getWriter();
  const r = up.readable.pipeThrough(down).getReader();
  w.write("abc");
  w.write("hé");
  w.close();
  for (;;) {
    const x = await r.read();
    if (x.done) {
      break;
    }
    console.log(JSON.stringify(x.value));
  }
  console.log(dec.encoding, latin.encoding);
}
main();
