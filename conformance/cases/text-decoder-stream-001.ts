// TextDecoderStream (WHATWG Encoding) with a label read at run time: a
// sequence split across chunks decodes once it is whole, the BOM is
// dropped only ahead of the first output, what is left at the close
// flushes as U+FFFD (a TypeError when fatal), a chunk that is no
// BufferSource errors the stream, the legacy decoders keep their state
// across chunks, and the label converts before the options.
function show(v: any): string {
  if (typeof v === "string") {
    const u: string[] = [];
    for (let i = 0; i < v.length; i++) {
      u.push(v.charCodeAt(i).toString(16));
    }
    return "s[" + u.join(" ") + "]";
  }
  return typeof v + ":" + String(v);
}
async function run(tag: string, ts: any, chunks: any[]): Promise<void> {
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
function u8(...b: number[]): Uint8Array {
  return new Uint8Array(b);
}
async function main(): Promise<void> {
  await run("basic", new TextDecoderStream(), [u8(0x61, 0xc3, 0xa9)]);
  await run("split-3", new TextDecoderStream(), [u8(0xe2, 0x82), u8(0xac)]);
  await run("split-4", new TextDecoderStream(), [u8(0xf0), u8(0x9f, 0x98), u8(0x80)]);
  await run("bom-split", new TextDecoderStream(), [u8(0xef, 0xbb), u8(0xbf, 0x61)]);
  await run("bom-keep", new TextDecoderStream("utf-8", { ignoreBOM: true }), [
    u8(0xef, 0xbb),
    u8(0xbf, 0x61),
  ]);
  await run("bom-late", new TextDecoderStream(), [u8(0x61), u8(0xef, 0xbb, 0xbf)]);
  await run("bom-only-first", new TextDecoderStream(), [
    u8(0xef, 0xbb, 0xbf),
    u8(0xef, 0xbb, 0xbf, 0x62),
  ]);
  await run("flush-incomplete", new TextDecoderStream(), [u8(0x61, 0xe2, 0x82)]);
  await run("flush-incomplete-fatal", new TextDecoderStream("utf-8", { fatal: true }), [
    u8(0x61, 0xe2, 0x82),
  ]);
  await run("invalid", new TextDecoderStream(), [u8(0x61, 0xff, 0x62)]);
  await run("invalid-fatal", new TextDecoderStream("utf-8", { fatal: true }), [
    u8(0x61),
    u8(0xff),
    u8(0x62),
  ]);
  await run("not-buffer-string", new TextDecoderStream(), ["abc"]);
  await run("not-buffer-undefined", new TextDecoderStream(), [undefined]);
  await run("not-buffer-null", new TextDecoderStream(), [null]);
  await run("not-buffer-array", new TextDecoderStream(), [[0x61]]);
  const ab = new ArrayBuffer(2);
  new Uint8Array(ab).set([0x68, 0x69]);
  await run("arraybuffer-dataview-u16", new TextDecoderStream(), [
    ab,
    new DataView(ab, 1),
    new Uint16Array([0x6a6b]),
  ]);
  await run("empty-chunks", new TextDecoderStream(), [u8(), u8(0x61), new ArrayBuffer(0)]);
  await run("utf16le-split", new TextDecoderStream("utf-16le"), [u8(0x61, 0x00, 0x62), u8(0x00)]);
  await run("utf16le-odd-flush", new TextDecoderStream("utf-16le"), [u8(0x61, 0x00, 0x62)]);
  await run("utf16le-pair-split", new TextDecoderStream("utf-16le"), [
    u8(0x3d, 0xd8),
    u8(0x00, 0xde),
  ]);
  await run("sjis-split", new TextDecoderStream("shift_jis"), [u8(0x82), u8(0xa0)]);
  const lab: any[] = ["UTF8", " utf-16le ", "latin1", "sjis"];
  for (const l of lab) {
    const d = new TextDecoderStream(l);
    console.log("label", JSON.stringify(l), d.encoding, d.fatal, d.ignoreBOM);
  }
  for (const l of ["replacement", "bogus", ""]) {
    try {
      new TextDecoderStream(l);
      console.log("label", l, "ok");
    } catch (e) {
      console.log("label", JSON.stringify(l), (e as any).name);
    }
  }
  try {
    new TextDecoderStream("utf-8", 5 as any);
    console.log("options 5 ok");
  } catch (e) {
    console.log("options 5", (e as any).name);
  }
  const f = new TextDecoderStream("utf-8", { fatal: 1, ignoreBOM: "x" } as any);
  console.log("flags", f.fatal, f.ignoreBOM, f.readable === f.readable);
  // WebIDL converts the label, then the options' members in order
  const seen: string[] = [];
  const label: any = {
    toString(): string {
      seen.push("label");
      return "utf-8";
    },
  };
  const opts: any = {
    get fatal(): boolean {
      seen.push("fatal");
      return false;
    },
    get ignoreBOM(): boolean {
      seen.push("ignoreBOM");
      return false;
    },
  };
  new TextDecoderStream(label, opts);
  console.log("order", seen.join(" / "));
}
main();
