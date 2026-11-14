// URLPattern (URL Pattern Standard): constructor strings: full URLs, opaque
// paths, IPv6 hosts, credentials, escaped separators.
// Entries of WPT urlpattern/resources/urlpatterntestdata.json (index noted
// on each); each prints the eight component patterns and hasRegExpGroups,
// then test() and every component of exec(), or the TypeError thrown.
const cases: any[] = [
  {"pattern": [{"protocol": "about", "pathname": "(blank|sourcedoc)"}], "inputs": ["about:blank"]},  // wpt 199
  {"pattern": [{"protocol": "data", "pathname": ":number([0-9]+)"}], "inputs": ["data:8675309"]},  // wpt 200
  {"pattern": [{"protocol": "javascript", "pathname": "var x = 1;"}], "inputs": [{"protocol": "javascript", "pathname": "var x = 1;"}]},  // wpt 206
  {"pattern": [{"pathname": "var x = 1;"}], "inputs": [{"protocol": "javascript", "pathname": "var x = 1;"}]},  // wpt 207
  {"pattern": [{"protocol": "javascript", "pathname": "var x = 1;"}], "inputs": [{"baseURL": "javascript:var x = 1;"}]},  // wpt 208
  {"pattern": [{"protocol": "(data|javascript)", "pathname": "var x = 1;"}], "inputs": [{"protocol": "javascript", "pathname": "var x = 1;"}]},  // wpt 209
  {"pattern": [{"protocol": "(https|javascript)", "pathname": "var x = 1;"}], "inputs": [{"protocol": "javascript", "pathname": "var x = 1;"}]},  // wpt 210
  {"pattern": [{"pathname": "var x = 1;"}], "inputs": [{"pathname": "var x = 1;"}]},  // wpt 211
  {"pattern": ["https://example.com:8080/foo?bar#baz"], "inputs": [{"pathname": "/foo", "search": "bar", "hash": "baz", "baseURL": "https://example.com:8080"}]},  // wpt 214
  {"pattern": ["/foo"], "inputs": null},  // wpt 216
  {"pattern": ["example.com/foo"], "inputs": null},  // wpt 217
  {"pattern": ["http{s}?://{*.}?example.com/:product/:endpoint"], "inputs": ["https://sub.example.com/foo/bar"]},  // wpt 218
  {"pattern": ["https://example.com?foo"], "inputs": ["https://example.com/?foo"]},  // wpt 219
  {"pattern": ["https://example.com#foo"], "inputs": ["https://example.com/#foo"]},  // wpt 220
  {"pattern": ["https://example.com:8080?foo"], "inputs": ["https://example.com:8080/?foo"]},  // wpt 221
  {"pattern": ["https://example.com:8080#foo"], "inputs": ["https://example.com:8080/#foo"]},  // wpt 222
  {"pattern": ["https://example.com/?foo"], "inputs": ["https://example.com/?foo"]},  // wpt 223
  {"pattern": ["https://example.com/#foo"], "inputs": ["https://example.com/#foo"]},  // wpt 224
  {"pattern": ["https://example.com/*?foo"], "inputs": ["https://example.com/?foo"]},  // wpt 225
  {"pattern": ["https://example.com/*\\?foo"], "inputs": ["https://example.com/?foo"]},  // wpt 226
  {"pattern": ["https://example.com/:name?foo"], "inputs": ["https://example.com/bar?foo"]},  // wpt 227
  {"pattern": ["https://example.com/:name\\?foo"], "inputs": ["https://example.com/bar?foo"]},  // wpt 228
  {"pattern": ["https://example.com/(bar)?foo"], "inputs": ["https://example.com/bar?foo"]},  // wpt 229
  {"pattern": ["https://example.com/(bar)\\?foo"], "inputs": ["https://example.com/bar?foo"]},  // wpt 230
  {"pattern": ["https://example.com/{bar}?foo"], "inputs": ["https://example.com/bar?foo"]},  // wpt 231
  {"pattern": ["https://example.com/{bar}\\?foo"], "inputs": ["https://example.com/bar?foo"]},  // wpt 232
  {"pattern": ["https://example.com/"], "inputs": ["https://example.com:8080/"]},  // wpt 233
  {"pattern": ["data:foobar"], "inputs": null},  // wpt 234
  {"pattern": ["data\\:foobar"], "inputs": ["data:foobar"]},  // wpt 235
  {"pattern": ["https://{sub.}?example.com/foo"], "inputs": ["https://example.com/foo"]},  // wpt 236
  {"pattern": ["https://{sub.}?example{.com/}foo"], "inputs": ["https://example.com/foo"]},  // wpt 237
  {"pattern": ["{https://}example.com/foo"], "inputs": null},  // wpt 238
  {"pattern": ["https://(sub.)?example.com/foo"], "inputs": ["https://example.com/foo"]},  // wpt 239
  {"pattern": ["https://(sub.)?example(.com/)foo"], "inputs": ["https://example.com/foo"]},  // wpt 240
  {"pattern": ["(https://)example.com/foo"], "inputs": null},  // wpt 241
  {"pattern": ["https://{sub{.}}example.com/foo"], "inputs": null},  // wpt 242
  {"pattern": ["https://(sub(?:.))?example.com/foo"], "inputs": ["https://example.com/foo"]},  // wpt 243
  {"pattern": ["file:///foo/bar"], "inputs": ["file:///foo/bar"]},  // wpt 244
  {"pattern": ["data:"], "inputs": ["data:"]},  // wpt 245
  {"pattern": ["foo://bar"], "inputs": ["foo://bad_url_browser_interop"]},  // wpt 246
  {"pattern": ["https://example.com/foo?bar#baz"], "inputs": [{"protocol": "https:", "search": "?bar", "hash": "#baz", "baseURL": "http://example.com/foo"}]},  // wpt 248
  {"pattern": [{"protocol": "http{s}?:", "search": "?bar", "hash": "#baz"}], "inputs": ["http://example.com/foo?bar#baz"]},  // wpt 249
  {"pattern": ["https://foo\\:bar@example.com"], "inputs": ["https://foo:bar@example.com"]},  // wpt 256
  {"pattern": ["https://foo@example.com"], "inputs": ["https://foo@example.com"]},  // wpt 257
  {"pattern": ["https://\\:bar@example.com"], "inputs": ["https://:bar@example.com"]},  // wpt 258
  {"pattern": ["https://:user::pass@example.com"], "inputs": ["https://foo:bar@example.com"]},  // wpt 259
  {"pattern": ["https\\:foo\\:bar@example.com"], "inputs": ["https:foo:bar@example.com"]},  // wpt 260
  {"pattern": ["data\\:foo\\:bar@example.com"], "inputs": ["data:foo:bar@example.com"]},  // wpt 261
  {"pattern": ["https://foo{\\:}bar@example.com"], "inputs": ["https://foo:bar@example.com"]},  // wpt 262
  {"pattern": ["data{\\:}channel.html", "https://example.com"], "inputs": ["https://example.com/data:channel.html"]},  // wpt 263
  {"pattern": ["http://[\\:\\:1]/"], "inputs": ["http://[::1]/"]},  // wpt 264
  {"pattern": ["http://[\\:\\:1]:8080/"], "inputs": ["http://[::1]:8080/"]},  // wpt 265
  {"pattern": ["http://[\\:\\:a]/"], "inputs": ["http://[::a]/"]},  // wpt 266
  {"pattern": ["http://[:address]/"], "inputs": ["http://[::1]/"]},  // wpt 267
  {"pattern": ["http://[\\:\\:AB\\::num]/"], "inputs": ["http://[::ab:1]/"]},  // wpt 268
  {"pattern": [{"hostname": "[\\:\\:AB\\::num]"}], "inputs": [{"hostname": "[::ab:1]"}]},  // wpt 269
  {"pattern": [{"hostname": "[\\:\\:xY\\::num]"}], "inputs": null},  // wpt 270
  {"pattern": [{"hostname": "{[\\:\\:ab\\::num]}"}], "inputs": [{"hostname": "[::ab:1]"}]},  // wpt 271
  {"pattern": [{"hostname": "{[\\:\\::num\\:1]}"}], "inputs": [{"hostname": "[::ab:1]"}]},  // wpt 273
  {"pattern": [{"hostname": "[*\\:1]"}], "inputs": [{"hostname": "[::ab:1]"}]},  // wpt 275
  {"pattern": [{"hostname": "*\\:1]"}], "inputs": null},  // wpt 276
  {"pattern": ["https://foo{{@}}example.com"], "inputs": null},  // wpt 277
  {"pattern": ["https://foo{@example.com"], "inputs": null},  // wpt 278
  {"pattern": ["data\\:text/javascript,let x = 100/:tens?5;"], "inputs": ["data:text/javascript,let x = 100/5;"]},  // wpt 279
  {"pattern": ["https://www.example.com/*"], "inputs": ["https://www.example.com/x"]},  // wpt 358
  {"pattern": ["https://www.example.com/*"], "inputs": ["https://www.example.com/path/with/x"]},  // wpt 362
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
