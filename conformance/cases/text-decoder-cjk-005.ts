// Shift_JIS (Encoding §12.3.1) through a literal label: ASCII and 0x80
// as themselves, halfwidth katakana, JIS X 0208 pairs from both lead
// ranges, the EUDC rows to private use, an ASCII byte a broken pair
// restores to the queue, a TypeError when fatal, and a stream split at
// every byte.
const hex = (s: string): string =>
  Array.from(s, (c: string) => c.codePointAt(0)!.toString(16)).join(" ");
const d = new TextDecoder("shift_jis");
console.log(d.encoding, new TextDecoder("windows-31j").encoding, new TextDecoder("ms932").encoding);
const good: number[][] = [
  // backslash and tilde stay ASCII, 0x80, the first and last katakana
  [0x5c, 0x7e, 0x80, 0xa1, 0xdf],
  // 日本語, the first pointer, a pointer past the EUDC rows (FA 40)
  [0x93, 0xfa, 0x96, 0x7b, 0x8c, 0xea, 0x81, 0x40, 0xfa, 0x40],
  // the first and last EUDC pointers
  [0xf0, 0x40, 0xf9, 0xfc],
];
for (const b of good) {
  console.log(hex(d.decode(new Uint8Array(b))));
}
const bad: number[][] = [
  // a lead before 0x7F, before 0xFD
  [0x81, 0x7f, 0x81, 0xfd],
  // 0xA0 and 0xFD to 0xFF never lead
  [0xa0, 0xfd, 0xfe, 0xff],
  // a pair without an entry, its ASCII trail restored
  [0x85, 0x40],
  // an unfinished pair at the end
  [0x41, 0x93],
];
const fatal = new TextDecoder("sjis", { fatal: true });
for (const b of bad) {
  let r = "";
  try {
    r = hex(fatal.decode(new Uint8Array(b)));
  } catch (e) {
    r = (e as Error).name + " " + (e as Error).message;
  }
  console.log(hex(d.decode(new Uint8Array(b))), "|", r);
}
const all = new Uint8Array([0x93, 0xfa, 0xb1, 0x96, 0x7b, 0xf0, 0x40, 0x81, 0x30, 0x93]);
for (let cut = 0; cut <= all.length; cut++) {
  const s = d.decode(all.subarray(0, cut), { stream: true }) + d.decode(all.subarray(cut));
  console.log(cut, hex(s));
}
