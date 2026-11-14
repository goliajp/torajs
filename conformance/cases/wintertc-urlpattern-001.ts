// URLPattern (URL Pattern Standard): pathname patterns: fixed text, named
// groups, the segment and full wildcards, the ? + * modifiers and {} groups.
// Entries of WPT urlpattern/resources/urlpatterntestdata.json (index noted
// on each); each prints the eight component patterns and hasRegExpGroups,
// then test() and every component of exec(), or the TypeError thrown.
const cases: any[] = [
  {"pattern": [{"pathname": "/foo/bar"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 0
  {"pattern": [{"pathname": "/foo/bar"}], "inputs": [{"pathname": "/foo/ba"}]},  // wpt 1
  {"pattern": [{"pathname": "/foo/bar"}], "inputs": [{"pathname": "/foo/bar/"}]},  // wpt 2
  {"pattern": [{"pathname": "/foo/bar"}], "inputs": ["https://example.com/foo/bar"]},  // wpt 4
  {"pattern": [{"pathname": "/foo/bar"}], "inputs": [{"hostname": "example.com", "pathname": "/foo/bar"}]},  // wpt 6
  {"pattern": [{"pathname": "/foo/bar"}], "inputs": [{"pathname": "/foo/bar", "baseURL": "https://example.com"}]},  // wpt 8
  {"pattern": [{"pathname": "/foo/:bar"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 29
  {"pattern": [{"pathname": "/foo/([^\\/]+?)"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 30
  {"pattern": [{"pathname": "/foo/:bar"}], "inputs": [{"pathname": "/foo/index.html"}]},  // wpt 31
  {"pattern": [{"pathname": "/foo/:bar"}], "inputs": [{"pathname": "/foo/bar/"}]},  // wpt 32
  {"pattern": [{"pathname": "/foo/:bar"}], "inputs": [{"pathname": "/foo/"}]},  // wpt 33
  {"pattern": [{"pathname": "/foo/*"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 35
  {"pattern": [{"pathname": "/foo/*"}], "inputs": [{"pathname": "/foo/bar/baz"}]},  // wpt 37
  {"pattern": [{"pathname": "/foo/*"}], "inputs": [{"pathname": "/foo/"}]},  // wpt 39
  {"pattern": [{"pathname": "/foo/*"}], "inputs": [{"pathname": "/foo"}]},  // wpt 41
  {"pattern": [{"pathname": "/foo/:bar(.*)"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 42
  {"pattern": [{"pathname": "/foo/:bar(.*)"}], "inputs": [{"pathname": "/foo"}]},  // wpt 45
  {"pattern": [{"pathname": "/foo/:bar?"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 46
  {"pattern": [{"pathname": "/foo/:bar?"}], "inputs": [{"pathname": "/foo"}]},  // wpt 47
  {"pattern": [{"pathname": "/foo/:bar?"}], "inputs": [{"pathname": "/foo/"}]},  // wpt 48
  {"pattern": [{"pathname": "/foo/:bar+"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 51
  {"pattern": [{"pathname": "/foo/:bar+"}], "inputs": [{"pathname": "/foo/bar/baz"}]},  // wpt 52
  {"pattern": [{"pathname": "/foo/:bar+"}], "inputs": [{"pathname": "/foo"}]},  // wpt 53
  {"pattern": [{"pathname": "/foo/:bar*"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 56
  {"pattern": [{"pathname": "/foo/:bar*"}], "inputs": [{"pathname": "/foo"}]},  // wpt 58
  {"pattern": [{"pathname": "/foo/:bar*"}], "inputs": [{"pathname": "/foo/"}]},  // wpt 59
  {"pattern": [{"pathname": "/foo/*?"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 62
  {"pattern": [{"pathname": "/foo/*?"}], "inputs": [{"pathname": "/foo"}]},  // wpt 66
  {"pattern": [{"pathname": "/foo/(.*)+"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 73
  {"pattern": [{"pathname": "/foo/*+"}], "inputs": [{"pathname": "/foo"}]},  // wpt 78
  {"pattern": [{"pathname": "/foo/**"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 86
  {"pattern": [{"pathname": "/foo/**"}], "inputs": [{"pathname": "/foo"}]},  // wpt 90
  {"pattern": [{"pathname": "/foo{/bar}"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 97
  {"pattern": [{"pathname": "/foo{/bar}"}], "inputs": [{"pathname": "/foo"}]},  // wpt 99
  {"pattern": [{"pathname": "/foo{/bar}?"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 101
  {"pattern": [{"pathname": "/foo{/bar}?"}], "inputs": [{"pathname": "/foo"}]},  // wpt 103
  {"pattern": [{"pathname": "/foo{/bar}+"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 105
  {"pattern": [{"pathname": "/foo{/bar}+"}], "inputs": [{"pathname": "/foo/bar/bar"}]},  // wpt 106
  {"pattern": [{"pathname": "/foo{/bar}*"}], "inputs": [{"pathname": "/foo/bar"}]},  // wpt 110
  {"pattern": [{"pathname": "/foo{/bar}*"}], "inputs": [{"pathname": "/foo/bar/bar"}]},  // wpt 111
  {"pattern": [{"pathname": "/foo{/bar}*"}], "inputs": [{"pathname": "/foo"}]},  // wpt 113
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
