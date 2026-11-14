// URLPattern (URL Pattern Standard): baseURL: in the init, as the second
// constructor argument and as the base of a match; relative pathnames
// resolved against it, inherited components.
// Entries of WPT urlpattern/resources/urlpatterntestdata.json (index noted
// on each); each prints the eight component patterns and hasRegExpGroups,
// then test() and every component of exec(), or the TypeError thrown.
const cases: any[] = [
  {"pattern": [{"pathname": "/foo/bar"}], "inputs": [{"pathname": "/foo/bar", "baseURL": "https://example.com"}]},  // wpt 8
  {"pattern": [{"pathname": "/foo/bar"}], "inputs": [{"pathname": "/foo/bar/baz", "baseURL": "https://example.com"}]},  // wpt 9
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com?query#hash"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 10
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com?query#hash"}], "inputs": [{"hostname": "example.com", "pathname": "/foo/bar"}]},  // wpt 11
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com?query#hash"}], "inputs": [{"protocol": "https", "hostname": "example.com", "pathname": "/foo/bar"}]},  // wpt 12
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com"}], "inputs": [{"protocol": "https", "hostname": "example.com", "pathname": "/foo/bar"}]},  // wpt 13
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com?query#hash"}], "inputs": [{"protocol": "https", "hostname": "example.com", "pathname": "/foo/bar", "search": "otherquery", "hash": "otherhash"}]},  // wpt 15
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com"}], "inputs": [{"protocol": "https", "hostname": "example.com", "pathname": "/foo/bar", "search": "otherquery", "hash": "otherhash"}]},  // wpt 16
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com?otherquery#otherhash"}], "inputs": [{"protocol": "https", "hostname": "example.com", "pathname": "/foo/bar", "search": "otherquery", "hash": "otherhash"}]},  // wpt 17
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com?query#hash"}], "inputs": ["https://example.com/foo/bar"]},  // wpt 18
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com?query#hash"}], "inputs": ["https://example.com/foo/bar?otherquery#otherhash"]},  // wpt 19
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com?query#hash"}], "inputs": ["https://example.com/foo/bar?query#hash"]},  // wpt 20
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com?query#hash"}], "inputs": ["https://other.com/foo/bar"]},  // wpt 22
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com?query#hash"}], "inputs": [{"pathname": "/foo/bar", "baseURL": "https://example.com"}]},  // wpt 24
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com?query#hash"}], "inputs": [{"pathname": "/foo/bar", "baseURL": "https://example.com?query#hash"}]},  // wpt 25
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com?query#hash"}], "inputs": [{"pathname": "/foo/bar/baz", "baseURL": "https://example.com"}]},  // wpt 26
  {"pattern": [{"pathname": "/foo/bar", "baseURL": "https://example.com?query#hash"}], "inputs": [{"pathname": "/foo/bar", "baseURL": "http://example.com"}]},  // wpt 28
  {"pattern": [{"pathname": "/foo/bar"}], "inputs": [{"pathname": "foo/bar", "baseURL": "https://example.com"}]},  // wpt 183
  {"pattern": [{"pathname": "./foo/bar", "baseURL": "https://example.com"}], "inputs": [{"pathname": "foo/bar", "baseURL": "https://example.com"}]},  // wpt 185
  {"pattern": [{"pathname": "", "baseURL": "https://example.com"}], "inputs": [{"pathname": "/", "baseURL": "https://example.com"}]},  // wpt 186
  {"pattern": [{"pathname": "{/bar}", "baseURL": "https://example.com/foo/"}], "inputs": [{"pathname": "./bar", "baseURL": "https://example.com/foo/"}]},  // wpt 187
  {"pattern": [{"pathname": "\\/bar", "baseURL": "https://example.com/foo/"}], "inputs": [{"pathname": "./bar", "baseURL": "https://example.com/foo/"}]},  // wpt 188
  {"pattern": [{"pathname": "b", "baseURL": "https://example.com/foo/"}], "inputs": [{"pathname": "./b", "baseURL": "https://example.com/foo/"}]},  // wpt 189
  {"pattern": [{"pathname": "foo/bar"}], "inputs": ["https://example.com/foo/bar"]},  // wpt 190
  {"pattern": [{"pathname": "foo/bar", "baseURL": "https://example.com"}], "inputs": ["https://example.com/foo/bar"]},  // wpt 191
  {"pattern": [{"pathname": ":name.html", "baseURL": "https://example.com"}], "inputs": ["https://example.com/foo.html"]},  // wpt 192
  {"pattern": [{"pathname": "/foo/bar"}], "inputs": ["./foo/bar", "https://example.com"]},  // wpt 212
  {"pattern": [{"pathname": "/foo/bar"}], "inputs": [{"pathname": "/foo/bar"}, "https://example.com"]},  // wpt 213
  {"pattern": ["/foo?bar#baz", "https://example.com:8080"], "inputs": [{"pathname": "/foo", "search": "bar", "hash": "baz", "baseURL": "https://example.com:8080"}]},  // wpt 215
  {"pattern": ["?bar#baz", "https://example.com/foo"], "inputs": ["?bar#baz", "https://example.com/foo"]},  // wpt 250
  {"pattern": ["?bar", "https://example.com/foo#baz"], "inputs": ["?bar", "https://example.com/foo#snafu"]},  // wpt 251
  {"pattern": ["#baz", "https://example.com/foo?bar"], "inputs": ["#baz", "https://example.com/foo?bar"]},  // wpt 252
  {"pattern": ["#baz", "https://example.com/foo"], "inputs": ["#baz", "https://example.com/foo"]},  // wpt 253
  {"pattern": [{"pathname": "*"}], "inputs": ["foo", "data:data-urls-cannot-be-base-urls"]},  // wpt 254
  {"pattern": [{"pathname": "*"}], "inputs": ["foo", "not|a|valid|url"]},  // wpt 255
  {"pattern": [{"pathname": "/foo", "baseURL": ""}], "inputs": null},  // wpt 281
  {"pattern": ["/foo", ""], "inputs": null},  // wpt 282
  {"pattern": [{"pathname": "/foo"}, "https://example.com"], "inputs": null},  // wpt 283
  {"pattern": [{"search": "foo", "baseURL": "https://example.com/a/+/b"}], "inputs": [{"search": "foo", "baseURL": "https://example.com/a/+/b"}]},  // wpt 348
  {"pattern": [{"hash": "foo", "baseURL": "https://example.com/?q=*&v=?&hmm={}&umm=()"}], "inputs": [{"hash": "foo", "baseURL": "https://example.com/?q=*&v=?&hmm={}&umm=()"}]},  // wpt 349
  {"pattern": ["#foo", "https://example.com/?q=*&v=?&hmm={}&umm=()"], "inputs": ["https://example.com/?q=*&v=?&hmm={}&umm=()#foo"]},  // wpt 350
];
const comps = ["protocol", "username", "password", "hostname", "port", "pathname", "search", "hash"];
function make(a: any[]): URLPattern {
  if (a.length === 0) {
    return new URLPattern();
  }
  if (a.length === 1) {
    return new URLPattern(a[0]);
  }
  if (a.length === 2) {
    return new URLPattern(a[0], a[1]);
  }
  return new URLPattern(a[0], a[1], a[2]);
}
function made(i: number, a: any[]): URLPattern | null {
  try {
    return make(a);
  } catch (e) {
    console.log(i, "constructor", e instanceof TypeError ? "TypeError" : "other");
    return null;
  }
}
function test(p: URLPattern, a: any[]): boolean {
  if (a.length === 0) {
    return p.test();
  }
  return a.length === 1 ? p.test(a[0]) : p.test(a[0], a[1]);
}
function exec(p: URLPattern, a: any[]): any {
  if (a.length === 0) {
    return p.exec();
  }
  return a.length === 1 ? p.exec(a[0]) : p.exec(a[0], a[1]);
}
function shown(v: any): string {
  if (typeof v === "string") {
    return JSON.stringify(v);
  }
  const keys = Object.keys(v);
  return "{" + keys.map((k) => k + ":" + JSON.stringify(v[k])).join(",") + "}";
}
function groups(g: any): string {
  return Object.keys(g).map((k) => k + "=" + (g[k] === undefined ? "undefined" : JSON.stringify(g[k]))).join(",");
}
for (let i = 0; i < cases.length; i++) {
  const c: any = cases[i];
  const p = made(i, c.pattern);
  if (p === null) {
    continue;
  }
  const shape = [p.protocol, p.username, p.password, p.hostname, p.port, p.pathname, p.search, p.hash];
  console.log(i, shape.join(" | "), p.hasRegExpGroups);
  if (c.inputs === null) {
    continue;
  }
  let t = false;
  try {
    t = test(p, c.inputs);
  } catch (e) {
    console.log(i, "match", e instanceof TypeError ? "TypeError" : "other");
    continue;
  }
  const r: any = exec(p, c.inputs);
  if (r === null) {
    console.log(i, t, "null");
    continue;
  }
  console.log(i, t, r.inputs.map(shown).join(" "));
  for (const k of comps) {
    const m: any = r[k];
    console.log("  " + k, JSON.stringify(m.input), groups(m.groups));
  }
}
