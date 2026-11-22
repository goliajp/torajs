// Compressed input a DecompressionStream cannot decode is a TypeError
// that errors the stream: malformed bytes, a wrong checksum, a zlib
// header that asks for a preset dictionary, and input that ends before
// the end of the compressed stream, which only the close finds.
const ZLIB = [
  120, 156, 203, 72, 205, 201, 201, 87, 200, 64, 34, 147, 243, 115, 11, 138, 82, 139, 139, 51, 243,
  243, 0, 165, 132, 11, 79,
];
const GZIP = [
  31, 139, 8, 0, 0, 0, 0, 0, 0, 19, 203, 72, 205, 201, 201, 87, 200, 64, 34, 147, 243, 115, 11, 138,
  82, 139, 139, 51, 243, 243, 0, 227, 156, 0, 81, 29, 0, 0, 0,
];

async function attempt(label: string, format: string, bytes: number[]): Promise<void> {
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
  const wrote = await w.write(new Uint8Array(bytes)).then(
    (): string => "write ok",
    (e: any): string => "write " + e.constructor.name,
  );
  const closed = await w.close().then(
    (): string => "close ok",
    (e: any): string => "close " + e.constructor.name,
  );
  console.log(label, wrote, closed, await reading);
}

async function main(): Promise<void> {
  await attempt("garbage deflate", "deflate", [1, 2, 3, 4, 5, 6, 7, 8]);
  await attempt("garbage deflate-raw", "deflate-raw", [0xff, 0xff, 0xff, 0xff]);
  await attempt("garbage gzip", "gzip", [0x1f, 0x8b, 9, 0, 0, 0, 0, 0, 0, 0]);
  await attempt("not gzip", "gzip", ZLIB);
  const badAdler = ZLIB.slice();
  badAdler[badAdler.length - 1] ^= 1;
  await attempt("bad adler", "deflate", badAdler);
  const badCrc = GZIP.slice();
  badCrc[badCrc.length - 8] ^= 1;
  await attempt("bad crc", "gzip", badCrc);
  const badSize = GZIP.slice();
  badSize[badSize.length - 4] ^= 1;
  await attempt("bad size", "gzip", badSize);
  // FDICT set, with the header check bits still right
  await attempt("dictionary", "deflate", [0x78, 0xbb, 0, 0, 0, 1, 3, 0]);
  await attempt("truncated deflate", "deflate", ZLIB.slice(0, 12));
  await attempt("truncated gzip", "gzip", GZIP.slice(0, GZIP.length - 3));
  await attempt("header only", "gzip", GZIP.slice(0, 5));
  await attempt("empty gzip", "gzip", []);
}
main();
