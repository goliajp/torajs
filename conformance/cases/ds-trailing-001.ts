// Bytes after the end of the compressed stream are a TypeError, whether
// they come in the chunk that ends it or in a later one. A gzip stream
// has one member, so a second member after the first is such bytes too;
// bun decompresses both members, and the expected output is the
// specification's.
const RAW = [
  203, 72, 205, 201, 201, 87, 200, 64, 34, 147, 243, 115, 11, 138, 82, 139, 139, 51, 243, 243, 0,
];
const ZLIB = [
  120, 156, 203, 72, 205, 201, 201, 87, 200, 64, 34, 147, 243, 115, 11, 138, 82, 139, 139, 51, 243,
  243, 0, 165, 132, 11, 79,
];
const GZIP = [
  31, 139, 8, 0, 0, 0, 0, 0, 0, 19, 203, 72, 205, 201, 201, 87, 200, 64, 34, 147, 243, 115, 11, 138,
  82, 139, 139, 51, 243, 243, 0, 227, 156, 0, 81, 29, 0, 0, 0,
];
const GZIP_ABC = [31, 139, 8, 0, 0, 0, 0, 0, 0, 19, 75, 76, 74, 6, 0, 194, 65, 36, 53, 3, 0, 0, 0];

async function attempt(label: string, format: string, chunks: number[][]): Promise<void> {
  const s = new DecompressionStream(format as any);
  const w = s.writable.getWriter();
  const r = s.readable.getReader();
  const reading = (async (): Promise<string> => {
    try {
      for (;;) {
        const a = await r.read();
        if (a.done) {
          return "read done";
        }
      }
    } catch (e: any) {
      return "read " + e.constructor.name;
    }
  })();
  const writes: string[] = [];
  for (const c of chunks) {
    writes.push(
      await w.write(new Uint8Array(c)).then(
        (): string => "ok",
        (e: any): string => e.constructor.name,
      ),
    );
  }
  const closed = await w.close().then(
    (): string => "close ok",
    (e: any): string => "close " + e.constructor.name,
  );
  console.log(label, "write " + writes.join(","), closed, await reading);
}

async function main(): Promise<void> {
  await attempt("raw whole", "deflate-raw", [RAW]);
  await attempt("raw same chunk", "deflate-raw", [RAW.concat([0])]);
  await attempt("raw later chunk", "deflate-raw", [RAW, [1, 2]]);
  await attempt("zlib same chunk", "deflate", [ZLIB.concat([0x78])]);
  await attempt("zlib later chunk", "deflate", [ZLIB, [0]]);
  await attempt("gzip later empty chunk", "gzip", [GZIP, []]);
  await attempt("gzip two members", "gzip", [GZIP.concat(GZIP_ABC)]);
  await attempt("gzip member later", "gzip", [GZIP, GZIP_ABC]);
}
main();
