// path.basename on POSIX: the last segment, trailing slashes ignored;
// a suffix is cut only from the segment's own characters and never
// when it is the whole segment
import { basename } from "node:path";

const plain: string[] = [
  "",
  "/",
  "//",
  ".",
  "..",
  "a",
  "/a",
  "a/",
  "/a/b/",
  "/a/b//",
  "//a",
  "a/b.js",
  "/dir/basename.ext",
  "basename.ext/",
  "basename.ext//",
  "aaa/bbb",
  "/aaa/",
  "/aaa/b",
  "/a/b",
  "\\dir\\basename.ext",
  "foo/.bar",
];
for (const p of plain) console.log(JSON.stringify(p), JSON.stringify(basename(p)));

const suffixed: string[][] = [
  ["a.js", ".js"],
  ["a.js", "js"],
  ["a.js", "a.js"],
  ["/a/a.js", "a.js"],
  ["aaa", "a"],
  ["aaa/bbb", "bbb"],
  ["aaa/bbb", "a/bbb"],
  ["aaa/bbb//", "bbb"],
  ["aaa/bbb", "bb"],
  ["aaa/bbb", "b"],
  ["/aaa/bbb", "/bbb"],
  ["/aaa/bbb", "a/bbb"],
  ["/aaa/bbb", "bbb"],
  ["/aaa/bbb//", "bbb"],
  ["/aaa/bbb", "bb"],
  ["/aaa/bbb", "b"],
  ["/aaa/bbb", "xbbb"],
  ["a/b/", "xb"],
  ["file.js.js", ".js"],
  ["file", ""],
  ["", "x"],
  ["a", "a"],
];
for (const [p, s] of suffixed) console.log(JSON.stringify(p), JSON.stringify(s), JSON.stringify(basename(p, s)));
