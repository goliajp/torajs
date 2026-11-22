// A CompressionStream chunk that is no BufferSource is a TypeError, and
// the stream errors: the write and the pending read both reject with it.
// bun compresses a string chunk; the standard refuses it, and the
// expected output is the specification's.
async function attempt(label: string, chunk: any): Promise<void> {
  const cs = new CompressionStream("deflate");
  const w = cs.writable.getWriter();
  const r = cs.readable.getReader();
  const read = r.read().then(
    (a: any): string => "read " + a.done,
    (e: any): string => "read " + e.constructor.name,
  );
  const wrote = w.write(chunk).then(
    (): string => "write ok",
    (e: any): string => "write " + e.constructor.name,
  );
  console.log(label, await wrote, await read);
}

async function main(): Promise<void> {
  await attempt("string", "hello");
  await attempt("number", 42);
  await attempt("undefined", undefined);
  await attempt("null", null);
  await attempt("array", [1, 2, 3]);
  await attempt("object", { length: 1, 0: 1 });
}
main();
