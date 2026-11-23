// Text piped through a TextEncoderStream, a CompressionStream, a
// DecompressionStream and a TextDecoderStream comes back as the same
// text, in each format.
async function main(): Promise<void> {
  const pieces = ["hé", "llo \uD83D", "\uDE00 w", "€rld ", "x".repeat(5000)];
  for (const f of ["deflate", "deflate-raw", "gzip"]) {
    const src = new ReadableStream<string>({
      start(c: ReadableStreamDefaultController<string>): void {
        for (const p of pieces) {
          c.enqueue(p);
        }
        c.close();
      },
    });
    const out = src
      .pipeThrough(new TextEncoderStream())
      .pipeThrough(new CompressionStream(f as any))
      .pipeThrough(new DecompressionStream(f as any))
      .pipeThrough(new TextDecoderStream());
    const r = out.getReader();
    let got = "";
    for (;;) {
      const x = await r.read();
      if (x.done) {
        break;
      }
      got += x.value;
    }
    console.log(f, got === pieces.join(""), got.length);
  }
}
main();
