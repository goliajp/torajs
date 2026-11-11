// Big5 (Encoding §11.1.1) through a literal label: common characters,
// the first and last pointers, entries in plane 2, the four pointers
// that decode to two code points, an ASCII byte a broken pair restores
// to the queue, a TypeError when fatal, and a stream split at every
// byte.
const hex = (s: string): string =>
  Array.from(s, (c: string) => c.codePointAt(0)!.toString(16)).join(" ");
const d = new TextDecoder("big5-hkscs");
console.log(d.encoding);
const good: number[][] = [
  // 中文, the first pointer (942), the last pointer (19781)
  [0x41, 0xa4, 0xa4, 0xa4, 0xe5, 0x87, 0x40, 0xfe, 0xfe],
  // plane 2 entries (pointers 947 and 975)
  [0x87, 0x45, 0x87, 0x61],
  // pointers 1133, 1135, 1164, 1166
  [0x88, 0x62, 0x88, 0x64, 0x88, 0xa3, 0x88, 0xa5],
];
for (const b of good) {
  console.log(hex(d.decode(new Uint8Array(b))));
}
const bad: number[][] = [
  // a lead before 0x7F, before a byte past the trail ranges
  [0xa4, 0x7f, 0xa4, 0xff],
  // a pointer below the index, its ASCII trail restored
  [0x81, 0x40],
  // 0x80 and 0xFF never lead
  [0x80, 0xff, 0x41],
  // an unfinished pair at the end
  [0x41, 0xa4],
];
const fatal = new TextDecoder("big5", { fatal: true });
for (const b of bad) {
  let r = "";
  try {
    r = hex(fatal.decode(new Uint8Array(b)));
  } catch (e) {
    r = (e as Error).name + " " + (e as Error).message;
  }
  console.log(hex(d.decode(new Uint8Array(b))), "|", r);
}
const all = new Uint8Array([0xa4, 0xa4, 0x88, 0x62, 0x87, 0x61, 0xa4, 0x41, 0xa4]);
for (let cut = 0; cut <= all.length; cut++) {
  const s = d.decode(all.subarray(0, cut), { stream: true }) + d.decode(all.subarray(cut));
  console.log(cut, hex(s));
}
