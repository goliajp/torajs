// path.parse and path.format on POSIX: parse splits root, dir, base,
// name and ext; format puts them back, a base winning over name + ext
// and an ext without its dot getting one
import { format, parse } from "node:path";

const paths: string[] = [
  "",
  "/",
  "//",
  ".",
  "..",
  "/..",
  "/../",
  "/home/user/dir/file.txt",
  "/home/user/a dir/another File.zip",
  "/home/user/a dir//another&File.",
  "/home/user/a$$$dir//another File.zip",
  "user/dir/another File.zip",
  "file",
  ".\\file",
  "./file",
  "C:\\foo",
  "/.foo",
  "/.foo.bar",
  "/foo/",
  "/foo//",
  "//foo",
  "//a/b.c",
  "a/b/",
  "/x/y.tar.gz",
  "...",
];
for (const p of paths) {
  const r = parse(p);
  console.log(JSON.stringify(p), r.root, "|", r.dir, "|", r.base, "|", r.name, "|", r.ext);
  console.log("  ", JSON.stringify(format(r)));
}

console.log(format({ root: "/", dir: "/home/user/dir", base: "file.txt", ext: ".txt", name: "file" }));
console.log(format({ root: "/", base: "file.txt", ext: "ignored" }));
console.log(format({ root: "/", name: "file", ext: ".txt" }));
console.log(format({ name: "x", ext: "png" }));
console.log(format({ dir: "a", name: "x", ext: ".y" }));
console.log(format({ dir: "/", root: "/", base: "b" }));
console.log(format({ root: "/r" }));
console.log(JSON.stringify(format({})));
