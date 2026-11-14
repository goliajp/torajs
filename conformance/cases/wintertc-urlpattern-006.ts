// URLPattern (URL Pattern Standard): ignoreCase, no arguments, invalid
// patterns, names outside ASCII and lone surrogates, named groups inside a
// regexp group.
// Entries of WPT urlpattern/resources/urlpatterntestdata.json (index noted
// on each); each prints the eight component patterns and hasRegExpGroups,
// then test() and every component of exec(), or the TypeError thrown.
// bun 1.4.4 also lists a named group inside a regexp group (wpt 366,
// 367) under the name "" ("/a" gives foo="a",="a"); the standard's groups
// are those of the component's group name list, which this file expects.
const cases: any[] = [
  {"pattern": [{"protocol": "(caf\u00e9)"}], "inputs": null},  // wpt 115
  {"pattern": [{"username": "(caf\u00e9)"}], "inputs": null},  // wpt 116
  {"pattern": [{"password": "(caf\u00e9)"}], "inputs": null},  // wpt 117
  {"pattern": [{"hostname": "(caf\u00e9)"}], "inputs": null},  // wpt 118
  {"pattern": [{"pathname": "(caf\u00e9)"}], "inputs": null},  // wpt 119
  {"pattern": [{"search": "(caf\u00e9)"}], "inputs": null},  // wpt 120
  {"pattern": [{"hash": "(caf\u00e9)"}], "inputs": null},  // wpt 121
  {"pattern": [{"pathname": "/:\u2118"}], "inputs": [{"pathname": "/foo"}]},  // wpt 133
  {"pattern": [{"pathname": "/:\u3400"}], "inputs": [{"pathname": "/foo"}]},  // wpt 140
  {"pattern": [{"pathname": "\ud83d \udeb2"}], "inputs": []},  // wpt 157
  {"pattern": [{"pathname": ":\ud83d \udeb2"}], "inputs": null},  // wpt 158
  {"pattern": [{"pathname": ":a\udb40\udd00b"}], "inputs": []},  // wpt 159
  {"pattern": [{"pathname": "test/:a\ud801\udc50b"}], "inputs": [{"pathname": "test/foo"}]},  // wpt 160
  {"pattern": [{"pathname": ":\ud83d\udeb2"}], "inputs": null},  // wpt 161
  {"pattern": ["(caf\u00e9)://foo"], "inputs": null},  // wpt 247
  {"pattern": [{}], "inputs": ["https://example.com/"]},  // wpt 307
  {"pattern": [], "inputs": ["https://example.com/"]},  // wpt 308
  {"pattern": [], "inputs": [{}]},  // wpt 309
  {"pattern": [], "inputs": []},  // wpt 310
  {"pattern": [{"pathname": "/foo/bar"}, {"ignoreCase": true}], "inputs": [{"pathname": "/FOO/BAR"}]},  // wpt 343
  {"pattern": [{"ignoreCase": true}], "inputs": [{"pathname": "/FOO/BAR"}]},  // wpt 344
  {"pattern": ["https://example.com:8080/foo?bar#baz", {"ignoreCase": true}], "inputs": [{"pathname": "/FOO", "search": "BAR", "hash": "BAZ", "baseURL": "https://example.com:8080"}]},  // wpt 345
  {"pattern": ["/foo?bar#baz", "https://example.com:8080", {"ignoreCase": true}], "inputs": [{"pathname": "/FOO", "search": "BAR", "hash": "BAZ", "baseURL": "https://example.com:8080"}]},  // wpt 346
  {"pattern": ["/foo?bar#baz", {"ignoreCase": true}, "https://example.com:8080"], "inputs": null},  // wpt 347
  {"pattern": ["((?R)):"], "inputs": null},  // wpt 364
  {"pattern": ["(\\H):"], "inputs": null},  // wpt 365
  {"pattern": [{"pathname": "/:foo((?<x>a))"}], "inputs": [{"pathname": "/a"}]},  // wpt 366
  {"pattern": [{"pathname": "/foo/(bar(?<x>baz))"}], "inputs": [{"pathname": "/foo/barbaz"}]},  // wpt 367
  {"pattern": [{"pathname": "/:\ud840\udc00"}], "inputs": [{"pathname": "/foo"}]},  // wpt 368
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
