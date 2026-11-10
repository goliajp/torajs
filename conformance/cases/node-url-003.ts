// node:url: the legacy url.parse algorithm and Url.prototype.format; the
// expected output is Node 26's (bun parses "http://a:b:c/" with the port
// moved into the path, where Node throws ERR_INVALID_ARG_VALUE, reads no
// host in "HTTP:a.com/b", where Node's host test reads the protocol as
// spelled, and stringifies a query object's arrays, objects and NaN
// where Node's querystring repeats, empties and drops them)
import { Url, format, parse } from "node:url";

function show(f: () => any) {
  try {
    console.log(JSON.stringify(f()));
  } catch (e: any) {
    console.log(e.name, e.code, JSON.stringify(e.message));
  }
}

for (const s of [
  "http://user:pa%20ss@Host.COM:8080/p/a/t/h?query=string#hash",
  "  HTTP://a.com\\b\\c?d\\e  ",
  "/p/a/t/h?x=1&y=2",
  "//host/p",
  "mailto:a@b.com",
  "javascript:alert(1)",
  "http://[::1]:3000/x",
  "http://a.com",
  "file:///etc/passwd",
  "a b/c d?e f#g h",
  "http://a@b@c/d",
  "http://a@b?@c",
  "ws://x.com:/y",
  "HTTP:a.com/b",
  "foo:bar",
  "?x=1",
  "#frag",
  "",
  "http://a.com/p#h?x",
  "http://a.com/'\"<>^`{|}",
  "http://a b.com/",
]) {
  show(() => parse(s));
}
show(() => parse("//host/p", false, true));
show(() => parse("/p?a=1&a=2&b=c+d&%zz=%E2%82&=x&&e", true).query);
show(() => parse("/p", true).query);
show(() => parse("http://h/p#x", true).query);
show(() => Object.getPrototypeOf(parse("/p?a", true).query));
show(() => parse("http://a:b:c/"));
show(() => parse("http://a[b/"));
show(() => (parse as any)(5));
console.log(parse("http://x/") instanceof Url);
console.log(parse("http://h.com/a?b#c").format(), format("HTTP://A.com/a b?c d#e f"));
show(() =>
  format({ protocol: "http", host: "a.com", pathname: "x/y", query: { a: [1, 2], b: "c d", e: [], f: {}, g: true, h: NaN } }),
);
show(() => format({ protocol: "mailto", pathname: "a@b" }));
show(() => format({ protocol: "file", pathname: "/x" }));
show(() => format({ hostname: "::1", port: 8, auth: "a b:c@", hash: "h", search: "s#t" }));
show(() => format({ pathname: "a?b#c", slashes: true }));
