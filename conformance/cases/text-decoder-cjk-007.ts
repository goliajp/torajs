// The multi-byte encodings through labels read at run time, so every
// CJK decoder is reached by the run-time dispatch: each label's name,
// a sample of each encoding whole, one byte at a time with stream, and
// fatal on a cut-off sequence.
const hex = (s: string): string =>
  Array.from(s, (c: string) => c.codePointAt(0)!.toString(16)).join(" ");
const samples: [string, number[]][] = [
  ["gbk", [0xc4, 0xe3, 0x80, 0x81, 0x30, 0x81, 0x30]],
  ["GB18030", [0x94, 0x39, 0xfc, 0x36, 0xa3, 0xa0]],
  ["cn-big5", [0xa4, 0xa4, 0x88, 0x62, 0x87, 0x61]],
  ["cseucpkdfmtjapanese", [0xc6, 0xfc, 0x8e, 0xb1, 0x8f, 0xa2, 0xaf]],
  ["ISO-2022-JP", [0x1b, 0x24, 0x42, 0x46, 0x7c, 0x1b, 0x28, 0x49, 0x31, 0x1b, 0x28, 0x42]],
  ["ms_kanji", [0x93, 0xfa, 0xb1, 0xf0, 0x40]],
  ["ks_c_5601-1987", [0xc7, 0xd1, 0x81, 0x41]],
];
for (const [label, b] of samples) {
  const d = new TextDecoder(label);
  const whole = hex(d.decode(new Uint8Array(b)));
  let one = "";
  for (const x of b) {
    one += d.decode(new Uint8Array([x]), { stream: true });
  }
  one += d.decode();
  let cut = "";
  try {
    cut = hex(new TextDecoder(label, { fatal: true }).decode(new Uint8Array(b.slice(0, 1))));
  } catch (e) {
    cut = (e as Error).name + " " + (e as Error).message;
  }
  console.log(d.encoding, "|", whole, "|", hex(one), "|", cut);
}
// decoders of different encodings keep their stream states apart
const labels = samples.map(([l]) => l);
const ds = labels.map((l: string) => new TextDecoder(l));
let mixed = "";
for (let i = 0; i < ds.length; i++) {
  mixed += ds[i].decode(new Uint8Array(samples[i][1].slice(0, 1)), { stream: true });
}
for (let i = 0; i < ds.length; i++) {
  mixed += "/" + ds[i].decode(new Uint8Array(samples[i][1].slice(1)));
}
console.log(hex(mixed));
