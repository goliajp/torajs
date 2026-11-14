// URLPattern (URL Pattern Standard): regexp groups, escapes, unnamed groups
// and the pattern string a part list generates back, v-flag class set
// operations.
// Entries of WPT urlpattern/resources/urlpatterntestdata.json (index noted
// on each); each prints the eight component patterns and hasRegExpGroups,
// then test() and every component of exec(), or the TypeError thrown.
const cases: any[] = [
  {"pattern": [{"pathname": "/(\\m)"}], "inputs": null},  // wpt 201
  {"pattern": [{"pathname": "/foo!"}], "inputs": [{"pathname": "/foo!"}]},  // wpt 202
  {"pattern": [{"pathname": "/foo\\:"}], "inputs": [{"pathname": "/foo:"}]},  // wpt 203
  {"pattern": [{"pathname": "/foo\\{"}], "inputs": [{"pathname": "/foo{"}]},  // wpt 204
  {"pattern": [{"pathname": "/foo\\("}], "inputs": [{"pathname": "/foo("}]},  // wpt 205
  {"pattern": [{"pathname": "/:id/:id"}], "inputs": null},  // wpt 280
  {"pattern": [{"pathname": ":name*"}], "inputs": [{"pathname": "foobar"}]},  // wpt 284
  {"pattern": [{"pathname": ":name+"}], "inputs": [{"pathname": "foobar"}]},  // wpt 285
  {"pattern": [{"pathname": ":name"}], "inputs": [{"pathname": "foobar"}]},  // wpt 286
  {"pattern": [{"pathname": "(foo)(.*)"}], "inputs": [{"pathname": "foobarbaz"}]},  // wpt 311
  {"pattern": [{"pathname": "{(foo)bar}(.*)"}], "inputs": [{"pathname": "foobarbaz"}]},  // wpt 312
  {"pattern": [{"pathname": "(foo)?(.*)"}], "inputs": [{"pathname": "foobarbaz"}]},  // wpt 313
  {"pattern": [{"pathname": "{:foo}(.*)"}], "inputs": [{"pathname": "foobarbaz"}]},  // wpt 314
  {"pattern": [{"pathname": "{:foo}(barbaz)"}], "inputs": [{"pathname": "foobarbaz"}]},  // wpt 315
  {"pattern": [{"pathname": "{:foo}{(.*)}"}], "inputs": [{"pathname": "foobarbaz"}]},  // wpt 316
  {"pattern": [{"pathname": "{:foo}{(.*)bar}"}], "inputs": [{"pathname": "foobarbaz"}]},  // wpt 317
  {"pattern": [{"pathname": "{:foo}{bar(.*)}"}], "inputs": [{"pathname": "foobarbaz"}]},  // wpt 318
  {"pattern": [{"pathname": "{:foo}:bar(.*)"}], "inputs": [{"pathname": "foobarbaz"}]},  // wpt 319
  {"pattern": [{"pathname": "{:foo}?(.*)"}], "inputs": [{"pathname": "foobarbaz"}]},  // wpt 320
  {"pattern": [{"pathname": "{:foo\\bar}"}], "inputs": [{"pathname": "foobar"}]},  // wpt 321
  {"pattern": [{"pathname": "{:foo\\.bar}"}], "inputs": [{"pathname": "foo.bar"}]},  // wpt 322
  {"pattern": [{"pathname": "{:foo(foo)bar}"}], "inputs": [{"pathname": "foobar"}]},  // wpt 323
  {"pattern": [{"pathname": "{:foo}bar"}], "inputs": [{"pathname": "foobar"}]},  // wpt 324
  {"pattern": [{"pathname": ":foo\\bar"}], "inputs": [{"pathname": "foobar"}]},  // wpt 325
  {"pattern": [{"pathname": ":foo{}(.*)"}], "inputs": [{"pathname": "foobar"}]},  // wpt 326
  {"pattern": [{"pathname": ":foo{}bar"}], "inputs": [{"pathname": "foobar"}]},  // wpt 327
  {"pattern": [{"pathname": ":foo{}?bar"}], "inputs": [{"pathname": "foobar"}]},  // wpt 328
  {"pattern": [{"pathname": "*{}**?"}], "inputs": [{"pathname": "foobar"}]},  // wpt 329
  {"pattern": [{"pathname": ":foo(baz)(.*)"}], "inputs": [{"pathname": "bazbar"}]},  // wpt 330
  {"pattern": [{"pathname": ":foo(baz)bar"}], "inputs": [{"pathname": "bazbar"}]},  // wpt 331
  {"pattern": [{"pathname": "*/*"}], "inputs": [{"pathname": "foo/bar"}]},  // wpt 332
  {"pattern": [{"pathname": "*\\/*"}], "inputs": [{"pathname": "foo/bar"}]},  // wpt 333
  {"pattern": [{"pathname": "*/{*}"}], "inputs": [{"pathname": "foo/bar"}]},  // wpt 334
  {"pattern": [{"pathname": "*//*"}], "inputs": [{"pathname": "foo/bar"}]},  // wpt 335
  {"pattern": [{"pathname": "/:foo."}], "inputs": [{"pathname": "/bar."}]},  // wpt 336
  {"pattern": [{"pathname": "/:foo.."}], "inputs": [{"pathname": "/bar.."}]},  // wpt 337
  {"pattern": [{"pathname": "./foo"}], "inputs": [{"pathname": "./foo"}]},  // wpt 338
  {"pattern": [{"pathname": "../foo"}], "inputs": [{"pathname": "../foo"}]},  // wpt 339
  {"pattern": [{"pathname": ":foo./"}], "inputs": [{"pathname": "bar./"}]},  // wpt 340
  {"pattern": [{"pathname": ":foo../"}], "inputs": [{"pathname": "bar../"}]},  // wpt 341
  {"pattern": [{"pathname": "/:foo\\bar"}], "inputs": [{"pathname": "/bazbar"}]},  // wpt 342
  {"pattern": [{"pathname": "/([[a-z]--a])"}], "inputs": [{"pathname": "/a"}]},  // wpt 351
  {"pattern": [{"pathname": "/([[a-z]--a])"}], "inputs": [{"pathname": "/z"}]},  // wpt 352
  {"pattern": [{"pathname": "/([\\d&&[0-1]])"}], "inputs": [{"pathname": "/0"}]},  // wpt 353
  {"pattern": [{"pathname": "/([\\d&&[0-1]])"}], "inputs": [{"pathname": "/3"}]},  // wpt 354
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
