// URLPattern (URL Pattern Standard): each component and its
// canonicalization: protocol, username, password, hostname, port, pathname,
// search, hash; percent-encoding, default ports, refused hostnames.
// Entries of WPT urlpattern/resources/urlpatterntestdata.json (index noted
// on each); each prints the eight component patterns and hasRegExpGroups,
// then test() and every component of exec(), or the TypeError thrown.
const cases: any[] = [
  {"pattern": [{"protocol": ":caf\u00e9"}], "inputs": [{"protocol": "foo"}]},  // wpt 122
  {"pattern": [{"username": ":caf\u00e9"}], "inputs": [{"username": "foo"}]},  // wpt 123
  {"pattern": [{"password": ":caf\u00e9"}], "inputs": [{"password": "foo"}]},  // wpt 124
  {"pattern": [{"hostname": ":caf\u00e9"}], "inputs": [{"hostname": "foo"}]},  // wpt 125
  {"pattern": [{"pathname": "/:caf\u00e9"}], "inputs": [{"pathname": "/foo"}]},  // wpt 126
  {"pattern": [{"search": ":caf\u00e9"}], "inputs": [{"search": "foo"}]},  // wpt 127
  {"pattern": [{"hash": ":caf\u00e9"}], "inputs": [{"hash": "foo"}]},  // wpt 128
  {"pattern": [{"protocol": ":\u2118"}], "inputs": [{"protocol": "foo"}]},  // wpt 129
  {"pattern": [{"protocol": ":\u3400"}], "inputs": [{"protocol": "foo"}]},  // wpt 136
  {"pattern": [{"protocol": "(.*)"}], "inputs": [{"protocol": "caf\u00e9"}]},  // wpt 143
  {"pattern": [{"protocol": "(.*)"}], "inputs": [{"protocol": "cafe"}]},  // wpt 144
  {"pattern": [{"protocol": "foo-bar"}], "inputs": [{"protocol": "foo-bar"}]},  // wpt 145
  {"pattern": [{"username": "caf%C3%A9"}], "inputs": [{"username": "caf\u00e9"}]},  // wpt 146
  {"pattern": [{"username": "caf\u00e9"}], "inputs": [{"username": "caf\u00e9"}]},  // wpt 147
  {"pattern": [{"username": "caf%c3%a9"}], "inputs": [{"username": "caf\u00e9"}]},  // wpt 148
  {"pattern": [{"password": "caf%C3%A9"}], "inputs": [{"password": "caf\u00e9"}]},  // wpt 149
  {"pattern": [{"password": "caf%c3%a9"}], "inputs": [{"password": "caf\u00e9"}]},  // wpt 151
  {"pattern": [{"port": ""}], "inputs": [{"protocol": "http", "port": "80"}]},  // wpt 162
  {"pattern": [{"protocol": "http", "port": "80"}], "inputs": [{"protocol": "http", "port": "80"}]},  // wpt 163
  {"pattern": [{"protocol": "http", "port": "80{20}?"}], "inputs": [{"protocol": "http", "port": "80"}]},  // wpt 164
  {"pattern": [{"protocol": "http", "port": "80 "}], "inputs": [{"protocol": "http", "port": "80"}]},  // wpt 165
  {"pattern": [{"protocol": "http", "port": "100000"}], "inputs": null},  // wpt 166
  {"pattern": [{"port": "80"}], "inputs": [{"protocol": "http", "port": "80"}]},  // wpt 167
  {"pattern": [{"protocol": "http{s}?", "port": "80"}], "inputs": [{"protocol": "http", "port": "80"}]},  // wpt 168
  {"pattern": [{"port": "80"}], "inputs": [{"port": "80"}]},  // wpt 169
  {"pattern": [{"port": "80"}], "inputs": [{"port": "8\t0"}]},  // wpt 170
  {"pattern": [{"port": "80"}], "inputs": [{"port": "80x"}]},  // wpt 171
  {"pattern": [{"port": "80"}], "inputs": [{"port": "80?x"}]},  // wpt 172
  {"pattern": [{"port": "80"}], "inputs": [{"port": "80\\x"}]},  // wpt 173
  {"pattern": [{"port": "(.*)"}], "inputs": [{"port": "invalid80"}]},  // wpt 174
  {"pattern": [{"protocol": "https", "port": "443*"}], "inputs": [{"protocol": "https", "port": "4430"}]},  // wpt 175
  {"pattern": [{"protocol": "https", "port": "*443"}], "inputs": [{"protocol": "https", "port": "1443"}]},  // wpt 176
  {"pattern": [{"pathname": "/foo/bar"}], "inputs": [{"pathname": "/foo/./bar"}]},  // wpt 177
  {"pattern": [{"pathname": "/foo/baz"}], "inputs": [{"pathname": "/foo/bar/../baz"}]},  // wpt 178
  {"pattern": [{"pathname": "/caf%C3%A9"}], "inputs": [{"pathname": "/caf\u00e9"}]},  // wpt 179
  {"pattern": [{"pathname": "/caf\u00e9"}], "inputs": [{"pathname": "/caf\u00e9"}]},  // wpt 180
  {"pattern": [{"pathname": "/caf%c3%a9"}], "inputs": [{"pathname": "/caf\u00e9"}]},  // wpt 181
  {"pattern": [{"pathname": "/foo/bar"}], "inputs": [{"pathname": "foo/bar"}]},  // wpt 182
  {"pattern": [{"pathname": "/foo/../bar"}], "inputs": [{"pathname": "/bar"}]},  // wpt 184
  {"pattern": [{"search": "q=caf%C3%A9"}], "inputs": [{"search": "q=caf\u00e9"}]},  // wpt 193
  {"pattern": [{"search": "q=caf\u00e9"}], "inputs": [{"search": "q=caf\u00e9"}]},  // wpt 194
  {"pattern": [{"search": "q=caf%c3%a9"}], "inputs": [{"search": "q=caf\u00e9"}]},  // wpt 195
  {"pattern": [{"hash": "caf%C3%A9"}], "inputs": [{"hash": "caf\u00e9"}]},  // wpt 196
  {"pattern": [{"hash": "caf\u00e9"}], "inputs": [{"hash": "caf\u00e9"}]},  // wpt 197
  {"pattern": [{"hash": "caf%c3%a9"}], "inputs": [{"hash": "caf\u00e9"}]},  // wpt 198
  {"pattern": [{"hostname": "bad hostname"}], "inputs": null},  // wpt 290
  {"pattern": [{"hostname": "bad#hostname"}], "inputs": [{"hostname": "bad"}]},  // wpt 291
  {"pattern": [{"hostname": "bad%hostname"}], "inputs": null},  // wpt 292
  {"pattern": [{"hostname": "bad/hostname"}], "inputs": [{"hostname": "bad"}]},  // wpt 293
  {"pattern": [{"hostname": "bad\\:hostname"}], "inputs": null},  // wpt 294
  {"pattern": [{"hostname": "bad<hostname"}], "inputs": null},  // wpt 295
  {"pattern": [{"hostname": "bad?hostname"}], "inputs": null},  // wpt 297
  {"pattern": [{"hostname": "bad@hostname"}], "inputs": null},  // wpt 298
  {"pattern": [{"hostname": "bad[hostname"}], "inputs": null},  // wpt 299
  {"pattern": [{"hostname": "bad\\\\hostname"}], "inputs": [{"hostname": "badhostname"}]},  // wpt 301
  {"pattern": [{"hostname": "bad\nhostname"}], "inputs": [{"hostname": "badhostname"}]},  // wpt 304
  {"pattern": [{"hostname": "bad\thostname"}], "inputs": [{"hostname": "badhostname"}]},  // wpt 306
  {"pattern": [{"protocol": "http", "hostname": "example.com/ignoredpath"}], "inputs": ["http://example.com/"]},  // wpt 355
  {"pattern": [{"protocol": "http", "hostname": "example.com\\?ignoredsearch"}], "inputs": ["http://example.com/"]},  // wpt 356
  {"pattern": [{"protocol": "http", "hostname": "example.com#ignoredhash"}], "inputs": ["http://example.com/"]},  // wpt 357
  {"pattern": [{"hostname": ":domain(.*)"}], "inputs": [{"hostname": "localhost"}]},  // wpt 363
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
  // one string: a pattern such as caf%c3%a9 holds a %c, which a console
  // formats only in its first argument
  console.log(i + " " + shape.join(" | ") + " " + p.hasRegExpGroups);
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
