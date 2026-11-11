// gb18030 and GBK (Encoding §10.2.1) through literal labels: one, two
// and four byte sequences up to U+10FFFF, the bytes a broken sequence
// restores to the queue, a TypeError when fatal, and a stream split at
// every byte.
const hex = (s: string): string =>
  Array.from(s, (c: string) => c.codePointAt(0)!.toString(16)).join(" ");
const gb = new TextDecoder("gb18030");
const gbk = new TextDecoder("GBK");
console.log(gb.encoding, gbk.encoding, new TextDecoder("gb2312").encoding);
const good: number[][] = [
  // ASCII, the euro, 你好
  [0x41, 0x80, 0xc4, 0xe3, 0xba, 0xc3],
  // the first two-byte pointer, 0xA3 0xA0 (U+3000), the last two-byte pointer
  [0x81, 0x40, 0xa3, 0xa0, 0xfe, 0xfe],
  // the first range, pointer 7457 (U+E7C7), the last BMP pointer
  [0x81, 0x30, 0x81, 0x30, 0x81, 0x35, 0xf4, 0x37, 0x84, 0x31, 0xa4, 0x39],
  // U+10000, U+1F600, U+10FFFF
  [0x90, 0x30, 0x81, 0x30, 0x94, 0x39, 0xfc, 0x36, 0xe3, 0x32, 0x9a, 0x35],
];
for (const b of good) {
  console.log(hex(gb.decode(new Uint8Array(b))), hex(gbk.decode(new Uint8Array(b))));
}
const bad: number[][] = [
  // broken at the fourth byte: the digit and the third byte go back
  [0x81, 0x30, 0x81, 0x41],
  // broken at the third byte: the digit and the byte go back
  [0x81, 0x30, 0x41],
  // a lead before an ASCII byte keeps the byte; 0xFF never leads
  [0x81, 0x7f, 0xff, 0x81, 0xff],
  // past the BMP ranges, past U+10FFFF
  [0x84, 0x31, 0xa5, 0x30, 0xe3, 0x32, 0x9a, 0x36],
  // an unfinished sequence at the end
  [0x41, 0x81, 0x30, 0x81],
];
const fatal = new TextDecoder("gb18030", { fatal: true });
for (const b of bad) {
  let r = "";
  try {
    r = hex(fatal.decode(new Uint8Array(b)));
  } catch (e) {
    r = (e as Error).name + " " + (e as Error).message;
  }
  console.log(hex(gb.decode(new Uint8Array(b))), "|", r);
}
const all = new Uint8Array([0x90, 0x30, 0x81, 0x30, 0xc4, 0xe3, 0x81, 0x30, 0x81, 0x41, 0x5a, 0x81]);
for (let cut = 0; cut <= all.length; cut++) {
  const s = gb.decode(all.subarray(0, cut), { stream: true }) + gb.decode(all.subarray(cut));
  console.log(cut, hex(s));
}
let one = "";
for (const b of all) {
  one += gbk.decode(new Uint8Array([b]), { stream: true });
}
console.log(hex(one + gbk.decode()));
