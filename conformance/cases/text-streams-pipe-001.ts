// A readable stream of strings piped through a TextEncoderStream and
// then a TextDecoderStream comes back as the same text, split pairs and
// all.
async function main(): Promise<void> {
  const pieces = ["hé", "llo \uD83D", "\uDE00 w", "€rld"];
  const src = new ReadableStream<string>({
    start(c: ReadableStreamDefaultController<string>): void {
      for (const p of pieces) {
        c.enqueue(p);
      }
      c.close();
    },
  });
  const out = src.pipeThrough(new TextEncoderStream()).pipeThrough(new TextDecoderStream());
  const r = out.getReader();
  const got: string[] = [];
  for (;;) {
    const x = await r.read();
    if (x.done) {
      break;
    }
    got.push(x.value);
  }
  console.log(got.length > 0, got.join("") === pieces.join(""), JSON.stringify(got.join("")));
  const bytes = new ReadableStream<Uint8Array>({
    start(c: ReadableStreamDefaultController<Uint8Array>): void {
      c.enqueue(new Uint8Array([0xe2, 0x82]));
      c.enqueue(new Uint8Array([0xac, 0x21]));
      c.close();
    },
  });
  const r2 = bytes.pipeThrough(new TextDecoderStream()).getReader();
  const parts: string[] = [];
  for (;;) {
    const x = await r2.read();
    if (x.done) {
      break;
    }
    parts.push(x.value);
  }
  console.log(JSON.stringify(parts));
}
main();
