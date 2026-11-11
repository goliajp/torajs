// EUC-JP (Encoding §12.1.1) through a literal label: JIS X 0208 pairs,
// halfwidth katakana after 0x8E, JIS X 0212 triples after 0x8F, an
// ASCII byte a broken pair restores to the queue, a TypeError when
// fatal, and a stream split at every byte.
const hex = (s: string): string =>
  Array.from(s, (c: string) => c.codePointAt(0)!.toString(16)).join(" ");
const d = new TextDecoder("x-euc-jp");
console.log(d.encoding);
const good: number[][] = [
  // 日本語, the first jis0208 pointer, pointer 8647 (an IBM extension)
  [0x41, 0xc6, 0xfc, 0xcb, 0xdc, 0xb8, 0xec, 0xa1, 0xa1, 0xfc, 0xfe],
  // the first and last halfwidth katakana
  [0x8e, 0xa1, 0x8e, 0xdf],
  // the first and last jis0212 pointers
  [0x8f, 0xa2, 0xaf, 0x8f, 0xed, 0xe3],
];
for (const b of good) {
  console.log(hex(d.decode(new Uint8Array(b))));
}
const bad: number[][] = [
  // a lead before an ASCII byte, before 0xFF
  [0xc6, 0x41, 0xc6, 0xff],
  // 0x8E before a byte past the katakana, 0x8F before an ASCII byte
  [0x8e, 0xe0, 0x8f, 0x41],
  // a jis0212 pointer without an entry, then 0x8F 0xA2 cut off
  [0x8f, 0xa1, 0xa1, 0x8f, 0xa2],
  // 0x80 and 0xFF never lead
  [0x80, 0xff],
];
const fatal = new TextDecoder("euc-jp", { fatal: true });
for (const b of bad) {
  let r = "";
  try {
    r = hex(fatal.decode(new Uint8Array(b)));
  } catch (e) {
    r = (e as Error).name + " " + (e as Error).message;
  }
  console.log(hex(d.decode(new Uint8Array(b))), "|", r);
}
const all = new Uint8Array([0x8f, 0xa2, 0xaf, 0xc6, 0xfc, 0x8e, 0xb1, 0xc6, 0x41, 0x8f]);
for (let cut = 0; cut <= all.length; cut++) {
  const s = d.decode(all.subarray(0, cut), { stream: true }) + d.decode(all.subarray(cut));
  console.log(cut, hex(s));
}
