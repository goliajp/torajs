// gunzip: n bytes of text built from the words on the command line are
// compressed once at level 6, then the gzip stream is decompressed r
// times. Every output byte is folded into a checksum, which is printed
// with the total output length; both are the same whichever deflate
// implementation made the stream. Under bun both directions go through
// Bun.gzipSync / Bun.gunzipSync with the libdeflate backend, bun's
// fastest gzip, on whole buffers; every other runtime uses
// CompressionStream / DecompressionStream, writing 64 KiB chunks to
// compress and 16 KiB chunks to decompress.
const n = parseInt(process.argv[2], 10)
const rounds = parseInt(process.argv[3], 10)
const words = new TextEncoder().encode(process.argv[4].split(',').join(' ') + ' ')
const input = new Uint8Array(n)
// the input comes from a MINSTD generator (seed * 48271 mod 2^31 - 1):
// every product stays below 2^53, so each runtime computes the same
// sequence in doubles without any rounding
let seed = 1
for (let at = 0; at < n; ) {
  seed = (seed * 48271) % 2147483647
  const w = seed % words.length
  for (let k = w; k < words.length && at < n; k = k + 1) {
    input[at] = words[k]
    at = at + 1
    if (words[k] === 32) break
  }
}

async function through(s: any, data: Uint8Array, step: number): Promise<Uint8Array[]> {
  const writer = s.writable.getWriter()
  const reader = s.readable.getReader()
  const outs: Uint8Array[] = []
  const reading = (async (): Promise<void> => {
    for (;;) {
      const a = await reader.read()
      if (a.done) return
      outs.push(a.value)
    }
  })()
  for (let at = 0; at < data.length; at = at + step) {
    await writer.write(data.subarray(at, Math.min(at + step, data.length)))
  }
  await writer.close()
  await reading
  return outs
}

const versions: any = process.versions
const bun: any = versions.bun === undefined ? undefined : (globalThis as any).Bun
let gz: Uint8Array
if (bun !== undefined) {
  gz = bun.gzipSync(input, { level: 6, library: 'libdeflate' })
} else {
  const parts = await through(new CompressionStream('gzip'), input, 65536)
  let clen = 0
  for (const p of parts) clen = clen + p.length
  gz = new Uint8Array(clen)
  let off = 0
  for (const p of parts) {
    gz.set(p, off)
    off = off + p.length
  }
}
let total = 0
let sum = 0
for (let r = 0; r < rounds; r = r + 1) {
  const outs: Uint8Array[] =
    bun !== undefined
      ? [bun.gunzipSync(gz, { library: 'libdeflate' })]
      : await through(new DecompressionStream('gzip'), gz, 16384)
  for (const o of outs) {
    total = total + o.length
    for (let i = 0; i < o.length; i = i + 1) sum = (sum * 31 + o[i]) >>> 0
  }
}
console.log(total, sum)
