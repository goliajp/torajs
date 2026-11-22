// Closing a CompressionStream that was given no bytes still writes a
// whole compressed stream in each format, which decompresses to nothing.
async function through(s: any, chunks: Uint8Array[]): Promise<Uint8Array> {
  const w = s.writable.getWriter();
  const r = s.readable.getReader();
  const parts: Uint8Array[] = [];
  const reading = (async (): Promise<void> => {
    for (;;) {
      const a = await r.read();
      if (a.done) {
        return;
      }
      parts.push(a.value);
    }
  })();
  for (const c of chunks) {
    await w.write(c);
  }
  await w.close();
  await reading;
  let n = 0;
  for (const p of parts) {
    n += p.length;
  }
  const all = new Uint8Array(n);
  let at = 0;
  for (const p of parts) {
    all.set(p, at);
    at += p.length;
  }
  return all;
}

async function main(): Promise<void> {
  for (const f of ["deflate", "deflate-raw", "gzip"]) {
    for (const chunks of [[], [new Uint8Array(0)]]) {
      const z = await through(new CompressionStream(f as any), chunks);
      const back = await through(new DecompressionStream(f as any), [z]);
      console.log(f, chunks.length, z.length > 0, back.length);
    }
  }
}
main();
