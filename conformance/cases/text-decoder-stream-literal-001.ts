// TextDecoderStreams constructed only with string literal labels decode
// UTF-16LE and Shift_JIS across chunks.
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
  console.log(tag, ts.encoding, out.join(" | "));
}
function u8(...b: number[]): Uint8Array {
  return new Uint8Array(b);
}
async function main(): Promise<void> {
  await run("utf16le", new TextDecoderStream("utf-16le"), [u8(0x68, 0x00, 0x69), u8(0x00, 0x3d, 0xd8), u8(0x00, 0xde)]);
  await run("utf16le-odd", new TextDecoderStream("utf-16le"), [u8(0x68, 0x00, 0x69)]);
  await run("utf16le-bom", new TextDecoderStream("utf-16le"), [u8(0xff), u8(0xfe, 0x61, 0x00)]);
  await run("sjis", new TextDecoderStream("shift_jis"), [u8(0x82), u8(0xa0, 0x82), u8(0xa2, 0x41)]);
  await run("sjis-fatal", new TextDecoderStream("shift_jis", { fatal: true }), [u8(0x41, 0x82)]);
}
main();
