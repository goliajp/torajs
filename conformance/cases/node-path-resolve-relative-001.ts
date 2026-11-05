// path.resolve, path.relative and path.isAbsolute on POSIX; only what
// does not depend on the working directory is printed as a path
import { isAbsolute, relative, resolve } from "node:path";

const abs: string[][] = [
  ["/var/lib", "../", "file/"],
  ["/var/lib", "/../", "file/"],
  ["/some/dir", ".", "/absolute/"],
  ["/foo/tmp.3/", "../tmp.3/cycles/root.js"],
  ["/a", "b", "", "c/"],
  ["/a/b", "/", ".."],
  ["/", ""],
  ["//a", "b//c"],
];
for (const args of abs) console.log(JSON.stringify(args), JSON.stringify(resolve(...args)));

const cwd = process.cwd();
console.log(isAbsolute(resolve()), resolve() === cwd, resolve("") === cwd);
console.log(resolve("x") === cwd + (cwd === "/" ? "" : "/") + "x");
console.log(resolve("a/b", "..") === resolve("a"));

const pairs: string[][] = [
  ["/var/lib", "/var"],
  ["/var/lib", "/bin"],
  ["/var/lib", "/var/lib"],
  ["/var/lib", "/var/apache"],
  ["/var/", "/var/lib"],
  ["/", "/var/lib"],
  ["/foo/test", "/foo/test/bar/package.json"],
  ["/Users/a/web/b/test/mails", "/Users/a/web/b"],
  ["/foo/bar/baz-quux", "/foo/bar/baz"],
  ["/foo/bar/baz", "/foo/bar/baz-quux"],
  ["/baz-quux", "/baz"],
  ["/baz", "/baz-quux"],
  ["/page1/page2/foo", "/"],
  ["/a//b/", "/a/c/"],
  ["a", "b"],
  ["a/b/c", "a/d"],
  ["a", "a/b/c"],
  ["", ""],
  ["x", "x/"],
];
for (const [f, t] of pairs) console.log(JSON.stringify(f), JSON.stringify(t), JSON.stringify(relative(f, t)));

for (const p of ["", "/", "//", "/a", "a", ".", "./a", "../a", " /a"]) {
  console.log(JSON.stringify(p), isAbsolute(p));
}
