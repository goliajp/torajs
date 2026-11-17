// A TextDecoderStream constructed only without a label or with a UTF-8
// literal decodes UTF-8 across chunks, with its BOM and fatal handling.
async function run(tag: string, ts: TextDecoderStream, chunks: Uint8Array[]): Promise<void> {
  const w = ts.writable.getWriter();
  const r = ts.readable.getReader();
  const out: string[] = [];
  const reading = (async (): Promise<void> => {
    try {
      for (;;) {
        const x = await r.read();
        if (x.done) {
          break;
        }
        out.push(JSON.stringify(x.value));
      }
      out.push("done");
    } catch (e) {
      out.push("rerr " + (e as any).name);
    }
  })();
  for (const c of chunks) {
    w.write(c).catch((e: any): void => {
      out.push("werr " + e.name);
    });
  }
  w.close().catch((e: any): void => {
    out.push("cerr " + e.name);
  });
  await reading;
  console.log(tag, ts.encoding, ts.fatal, ts.ignoreBOM, out.join(" | "));
}
async function main(): Promise<void> {
  const e = new TextEncoder().encode("héllo \u{1F600} w€rld");
  await run("whole", new TextDecoderStream(), [e]);
  const parts: Uint8Array[] = [];
  for (let i = 0; i < e.length; i += 3) {
    parts.push(e.subarray(i, i + 3));
  }
  await run("threes", new TextDecoderStream(), parts);
  await run("bom", new TextDecoderStream(), [new Uint8Array([0xef, 0xbb, 0xbf, 0x61])]);
  await run("bom-kept", new TextDecoderStream("utf-8", { ignoreBOM: true }), [
    new Uint8Array([0xef, 0xbb, 0xbf, 0x61]),
  ]);
  await run("fatal", new TextDecoderStream("UTF8", { fatal: true }), [new Uint8Array([0x61, 0xc3])]);
}
main();
