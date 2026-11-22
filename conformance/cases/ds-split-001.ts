// DecompressionStream gives back the original bytes however the
// compressed input is split: whole, in 7-byte pieces, or one byte at a
// time. The input is what zlib writes at level 6 for each format, and
// what CompressionStream writes.
const TEXT = "hello hello hello compression";
const ZLIB = [
  120, 156, 203, 72, 205, 201, 201, 87, 200, 64, 34, 147, 243, 115, 11, 138, 82, 139, 139, 51, 243,
  243, 0, 165, 132, 11, 79,
];
const RAW = [
  203, 72, 205, 201, 201, 87, 200, 64, 34, 147, 243, 115, 11, 138, 82, 139, 139, 51, 243, 243, 0,
];
const GZIP = [
  31, 139, 8, 0, 0, 0, 0, 0, 0, 19, 203, 72, 205, 201, 201, 87, 200, 64, 34, 147, 243, 115, 11, 138,
  82, 139, 139, 51, 243, 243, 0, 227, 156, 0, 81, 29, 0, 0, 0,
];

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

function pieces(b: Uint8Array, size: number): Uint8Array[] {
  const out: Uint8Array[] = [];
  for (let i = 0; i < b.length; i += size) {
    out.push(b.slice(i, i + size));
  }
  return out;
}

async function main(): Promise<void> {
  const dec = new TextDecoder();
  const vectors: [string, number[]][] = [
    ["deflate", ZLIB],
    ["deflate-raw", RAW],
    ["gzip", GZIP],
  ];
  for (const [f, v] of vectors) {
    const b = new Uint8Array(v);
    const got: string[] = [];
    for (const size of [b.length, 7, 1]) {
      got.push(dec.decode(await through(new DecompressionStream(f as any), pieces(b, size))));
    }
    console.log(f, got.every((s: string) => s === TEXT), got[0]);
  }
  // a larger input, compressed and decompressed in uneven chunks
  const big = new Uint8Array(200000);
  for (let i = 0; i < big.length; i++) {
    big[i] = (i * 7 + (i >> 9)) & 0xff;
  }
  for (const f of ["deflate", "deflate-raw", "gzip"]) {
    const z = await through(new CompressionStream(f as any), pieces(big, 65536));
    const back = await through(new DecompressionStream(f as any), pieces(z, 1000));
    let same = back.length === big.length;
    for (let i = 0; same && i < big.length; i++) {
      same = back[i] === big[i];
    }
    console.log("round trip", f, same, z.length < big.length);
  }
}
main();
