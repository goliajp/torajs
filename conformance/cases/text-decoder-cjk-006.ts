// EUC-KR (Encoding §13.1.1) through a literal label: KS X 1001 pairs,
// the Unified Hangul Code extensions, the first and last pointers, an
// ASCII byte a broken pair restores to the queue, a TypeError when
// fatal, and a stream split at every byte.
const hex = (s: string): string =>
  Array.from(s, (c: string) => c.codePointAt(0)!.toString(16)).join(" ");
const d = new TextDecoder("korean");
console.log(d.encoding, new TextDecoder("windows-949").encoding);
const good: number[][] = [
  // 한국어
  [0x41, 0xc7, 0xd1, 0xb1, 0xb9, 0xbe, 0xee],
  // the first pointer (a UHC extension), the last pointer
  [0x81, 0x41, 0xfd, 0xfe],
  // KS X 1001 symbols and hanja
  [0xa1, 0xa1, 0xa3, 0xc1, 0xec, 0xe9],
];
for (const b of good) {
  console.log(hex(d.decode(new Uint8Array(b))));
}
const bad: number[][] = [
  // a lead before 0x40, before 0xFF
  [0x81, 0x40, 0xc7, 0xff],
  // 0x80 and 0xFF never lead
  [0x80, 0xff, 0x41],
  // pairs without an entry (past the last pointer), an ASCII trail restored
  [0xfe, 0xfe, 0xc9, 0x41],
  // an unfinished pair at the end
  [0x41, 0xc7],
];
const fatal = new TextDecoder("euc-kr", { fatal: true });
for (const b of bad) {
  let r = "";
  try {
    r = hex(fatal.decode(new Uint8Array(b)));
  } catch (e) {
    r = (e as Error).name + " " + (e as Error).message;
  }
  console.log(hex(d.decode(new Uint8Array(b))), "|", r);
}
const all = new Uint8Array([0xc7, 0xd1, 0x5a, 0xb1, 0xb9, 0x81, 0x40, 0xbe]);
for (let cut = 0; cut <= all.length; cut++) {
  const s = d.decode(all.subarray(0, cut), { stream: true }) + d.decode(all.subarray(cut));
  console.log(cut, hex(s));
}
