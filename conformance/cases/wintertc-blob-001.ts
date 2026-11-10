// new Blob(blobParts, options) from each kind of part (File API §3.1):
// an ArrayBuffer, a typed array and a DataView (their bytes, a view's
// window only), another Blob, and the USVString of anything else, UTF-8
// encoded with a lone surrogate as U+FFFD; the parts are any iterable;
// endings "native" turns CR LF and lone CR into LF (§3.1.1 convert line
// endings to native), "transparent" keeps them.
// The .expected follows the spec where bun 1.4.4 does not: bun reads a
// null part as nothing instead of "null" (WebIDL §3.2.24, a union with
// a USVString member converts null to that string), refuses an iterable
// that is not an array (sequence<BlobPart> takes any iterable, WebIDL
// §3.2.20), ignores endings "native", and copies a buffer part before
// reading the options (process blob parts, §3.1.1, gets the copy after
// every argument is converted).
async function show(label: string, b: Blob): Promise<void> {
  const u = await b.bytes();
  console.log(label, b.size, Array.from(u).join(","));
}

const buf = new ArrayBuffer(4);
new Uint8Array(buf).set([1, 2, 3, 4]);
await show("buffer", new Blob([buf]));
await show("view", new Blob([new Uint8Array(buf, 1, 2)]));
await show("dataview", new Blob([new DataView(buf, 2)]));
await show("u16", new Blob([new Uint16Array([0x4142])]));
await show("blob", new Blob([new Blob(["ab"]), new Blob([buf])]));
await show("string", new Blob(["hé\u{1F600}"]));
await show("surrogate", new Blob(["a\ud800b"]));
await show("others", new Blob([12 as any, true as any, null as any, { toString: () => "o" } as any]));
await show("empty", new Blob());
await show("undefined", new Blob(undefined));
await show("set", new Blob(new Set(["x", "y"]) as any));
await show("native", new Blob(["a\r\nb\nc\rd\r"], { endings: "native" }));
await show("transparent", new Blob(["a\r\nb\rc"], { endings: "transparent" }));
// a buffer part is read when the bytes are put together, after the
// options are converted
const late = new Uint8Array([7]);
const b = new Blob([late], {
  get type(): string {
    late[0] = 8;
    return "";
  },
} as any);
await show("late", b);
late[0] = 9;
await show("kept", b);
