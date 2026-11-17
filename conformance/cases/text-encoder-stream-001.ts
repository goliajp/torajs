// TextEncoderStream (WHATWG Encoding): each non-empty chunk encodes to
// one Uint8Array, a lead surrogate at a chunk's end waits for its trail,
// one left at the close encodes as U+FFFD, and a chunk converts through
// ToString (a Symbol errors the stream).
function show(v: any): string {
  if (v instanceof Uint8Array) {
    return "u8[" + Array.from(v).join(",") + "]";
  }
  return typeof v + ":" + String(v);
}
async function run(tag: string, chunks: any[]): Promise<void> {
  const ts = new TextEncoderStream();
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
        out.push(show(x.value));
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
  console.log(tag, out.join(" | "));
}
async function main(): Promise<void> {
  await run("basic", ["a", "é", "\u{1F600}"]);
  await run("split-pair", ["\uD83D", "\uDE00x"]);
  await run("lead-at-close", ["a\uD83D"]);
  await run("lead-then-bmp", ["\uD83D", "b"]);
  await run("lead-lead-trail", ["\uD83D\uD83D", "\uDE00"]);
  await run("lone-trail", ["\uDE00"]);
  await run("empty", ["", "a", ""]);
  await run("lead-empty-trail", ["\uD83D", "", "\uDE00"]);
  const o: any = {
    toString(): string {
      return "t";
    },
    valueOf(): number {
      return 1;
    },
  };
  await run("non-string", [42, null, undefined, true, o]);
  await run("symbol", ["a", Symbol("q"), "b"]);
  const ts = new TextEncoderStream();
  console.log(
    "encoding",
    ts.encoding,
    ts.readable instanceof ReadableStream,
    ts.writable instanceof WritableStream,
  );
}
main();
