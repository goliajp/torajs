// Encoding §4.2 "get an encoding": a label read at run time is trimmed
// of ASCII whitespace, matched ASCII case-insensitively, and the decoder
// answers the encoding's name in lowercase (§8.2 encoding getter). The
// replacement encoding and an unknown label are a RangeError (§8.2
// constructor step 2).
const labels: string[] = [
  "unicode-1-1-utf-8", "UTF8", " utf-8\t", "866", "csibm866", "l2", "ISO_8859-2:1987",
  "iso-ir-109", "l3", "latin3", "iso88594", "cyrillic", "iso-8859-5", "arabic", "asmo-708",
  "ecma-114", "iso-8859-6-i", "greek", "ecma-118", "sun_eu_greek", "hebrew", "iso-8859-8-e",
  "visual", "csiso88598i", "logical", "iso-8859-8-i", "l6", "latin6", "iso885913",
  "iso8859-14", "csisolatin9", "l9", "iso-8859-16", "cskoi8r", "koi", "koi8_r", "koi8-ru",
  "koi8-u", "csmacintosh", "mac", "x-mac-roman", "dos-874", "tis-620", "iso-8859-11",
  "cp1250", "x-cp1251", "ansi_x3.4-1968", "ascii", "latin1", "us-ascii", "iso-8859-1",
  "windows-1252", "cp819", "ibm819", "l1", "x-cp1253", "iso-8859-9", "latin5", "l5",
  "cp1255", "cp1256", "x-cp1257", "windows-1258", "x-mac-ukrainian", "x-mac-cyrillic",
  "utf-16", "UTF-16LE", "ucs-2", "unicode", "csunicode", "iso-10646-ucs-2",
  "unicodefeff", "utf-16be", "unicodefffe", "x-user-defined", "\n\f\r X-USER-DEFINED",
];
for (const l of labels) {
  console.log(JSON.stringify(l), new TextDecoder(l).encoding);
}
const rejected: string[] = [
  "replacement", "csiso2022kr", "hz-gb-2312", "iso-2022-cn", "iso-2022-cn-ext",
  "iso-2022-kr", "", "foo", "utf 8", " utf-8", "utf-8\u0000", "Koi8-r", "\vutf-8",
  "utf-32", "iso-8859-1 ",
];
for (const l of rejected) {
  try {
    console.log(JSON.stringify(l), new TextDecoder(l).encoding);
  } catch (e) {
    console.log(JSON.stringify(l), (e as Error).name);
  }
}
