// gzip at level 6: n bytes of text built from the words on the command
// line. The compressed bytes differ between deflate implementations, so
// what is printed is the gzip trailer (CRC-32 and length of the input,
// which the encoder computes over every byte) and whether the output came
// out smaller. Under bun the whole buffer goes through Bun.gzipSync with
// its libdeflate backend, bun's fastest gzip; every other runtime writes
// it through CompressionStream in 64 KiB chunks.
const n = parseInt(process.argv[2], 10)
const words = new TextEncoder().encode(process.argv[3].split(',').join(' ') + ' ')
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
const versions: any = process.versions
const bun: any = versions.bun === undefined ? undefined : (globalThis as any).Bun
const outs: Uint8Array[] = []
if (bun !== undefined) {
  outs.push(bun.gzipSync(input, { level: 6, library: 'libdeflate' }))
} else {
  const cs = new CompressionStream('gzip')
  const writer = cs.writable.getWriter()
  const reader = cs.readable.getReader()
  const reading = (async (): Promise<void> => {
    for (;;) {
      const a = await reader.read()
      if (a.done) return
      outs.push(a.value)
    }
  })()
  for (let at = 0; at < n; at = at + 65536) {
    await writer.write(input.subarray(at, Math.min(at + 65536, n)))
  }
  await writer.close()
  await reading
}
let total = 0
for (const o of outs) total = total + o.length
const tail = new Uint8Array(8)
let t = 8
for (let i = outs.length - 1; i >= 0 && t > 0; i = i - 1) {
  const o = outs[i]
  for (let j = o.length - 1; j >= 0 && t > 0; j = j - 1) {
    t = t - 1
    tail[t] = o[j]
  }
}
const crc = (tail[0] | (tail[1] << 8) | (tail[2] << 16) | (tail[3] << 24)) >>> 0
const size = (tail[4] | (tail[5] << 8) | (tail[6] << 16) | (tail[7] << 24)) >>> 0
console.log(crc.toString(16), size, total < n)
