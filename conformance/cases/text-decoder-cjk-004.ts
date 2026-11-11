// ISO-2022-JP (Encoding §12.2.1) through a literal label: the escape
// sequences into ASCII, JIS X 0201 Roman, halfwidth katakana and JIS X
// 0208, the error for two escapes in a row, a broken escape restoring
// its bytes in the state before it, the end of the queue in every
// state, a TypeError when fatal, and a stream split at every byte.
const hex = (s: string): string =>
  Array.from(s, (c: string) => c.codePointAt(0)!.toString(16)).join(" ");
const d = new TextDecoder("csISO2022JP");
console.log(d.encoding);
const bytes = (s: string): Uint8Array => Uint8Array.from(s, (c: string) => c.charCodeAt(0));
const good: string[] = [
  "a\x1b$BF|K\\\x1b(J\\~\x1b(I!_\x1b(B\\~",
  "\x1b$@F|\x1b(B",
  "\x1b$B!!t&\x1b(B",
];
for (const s of good) {
  console.log(hex(d.decode(bytes(s))));
}
const bad: string[] = [
  // shift out, shift in, a byte past 0x7F
  "\x0e\x0f\x80",
  // two escape sequences in a row
  "\x1b(B\x1b(Ja",
  // broken escapes restore their bytes in the state before them
  "\x1b(Z",
  "\x1bA",
  "\x1b$BF|\x1b(Z",
  // an escape before the trailing byte; pairs without an entry
  "\x1b$BF\x1b(Ba",
  "\x1b$B\x7f\x29\x21",
  // katakana past 0x5F; Roman shift out
  "\x1b(I\x60\x1b(J\x0e",
  // the end of the queue after an escape start, an escape, a leading byte
  "a\x1b",
  "a\x1b$",
  "\x1b$B\x1b$",
  "\x1b$BF",
  "\x1b$B",
];
const fatal = new TextDecoder("iso-2022-jp", { fatal: true });
for (const s of bad) {
  let r = "";
  try {
    r = hex(fatal.decode(bytes(s)));
  } catch (e) {
    r = (e as Error).name + " " + (e as Error).message;
  }
  console.log(hex(d.decode(bytes(s))), "|", r);
}
const all = bytes("\x1b$BF|K\\\x1b(I1\x1b(Bz\x1b(J\\\x1b$");
for (let cut = 0; cut <= all.length; cut++) {
  const s = d.decode(all.subarray(0, cut), { stream: true }) + d.decode(all.subarray(cut));
  console.log(cut, hex(s));
}
