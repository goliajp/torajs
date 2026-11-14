// Request construction (Fetch §5.4): the URL is parsed with no base (a
// relative one is a TypeError), the attributes take the standard's
// defaults, a method is a token (CONNECT, TRACE and TRACK forbidden)
// and the six standard ones are upper-cased in any case, and each
// RequestInit enumeration refuses a value outside it. bun 1.4.4 differs:
// it upper-cases only lowercase spellings ("Patch" and "custom" become
// GET), accepts any method, defaults credentials to "include" and the
// referrer to "", accepts any credentials, referrerPolicy, priority and
// duplex, accepts mode "navigate", cache "only-if-cached", a PUT in
// no-cors mode, a non-null window, a number as the init and a URL with
// credentials, and has no isReloadNavigation, isHistoryNavigation or
// duplex attribute; the expected output follows the standard.
function attempt(label: string, f: () => void): void {
  try {
    f();
    console.log(label, "ok");
  } catch (e) {
    console.log(label, (e as Error).name, e instanceof TypeError);
  }
}
const r = new Request("https://example.com/a/../b?x=1#h");
console.log(r.url, r.method, r.redirect, r.mode, r.credentials, r.cache);
console.log(JSON.stringify(r.referrer), JSON.stringify(r.referrerPolicy), JSON.stringify(r.integrity));
console.log(r.keepalive, JSON.stringify(r.destination), r.bodyUsed, r.body, r.duplex);
console.log(r.isReloadNavigation, r.isHistoryNavigation);
console.log(Object.prototype.toString.call(r), String(r));
console.log(r.signal instanceof AbortSignal, r.signal.aborted);
for (const m of ["get", "post", "Patch", "delete", "options", "head", "put", "custom"]) {
  console.log(new Request("http://a/", { method: m }).method);
}
for (const m of ["CONNECT", "trace", "track", "bad method", "", "é"]) {
  attempt("method " + m, () => new Request("http://a/", { method: m }));
}
attempt("relative", () => new Request("/rel"));
attempt("credentials in url", () => new Request("http://u:p@a/"));
attempt("not a url", () => new Request("http://[x"));
for (const k of ["redirect", "mode", "credentials", "cache", "referrerPolicy", "priority", "duplex"]) {
  attempt(k, () => new Request("http://a/", { [k]: "zzz" }));
}
attempt("navigate", () => new Request("http://a/", { mode: "navigate" }));
attempt("only-if-cached", () => new Request("http://a/", { cache: "only-if-cached" }));
attempt("only-if-cached same-origin", () => new Request("http://a/", { cache: "only-if-cached", mode: "same-origin" }));
attempt("no-cors PUT", () => new Request("http://a/", { mode: "no-cors", method: "PUT" }));
attempt("window", () => new Request("http://a/", { window: {} }));
attempt("init number", () => new Request("http://a/", 5 as any));
const s = new Request("http://a/", {
  redirect: "manual", mode: "same-origin", credentials: "omit", cache: "no-store",
  referrer: "", referrerPolicy: "no-referrer", integrity: "sha256-x", keepalive: 1 as any,
});
console.log(s.redirect, s.mode, s.credentials, s.cache, JSON.stringify(s.referrer), s.referrerPolicy, s.integrity, s.keepalive);
console.log(new Request("http://a/", { referrer: "http://b/c" }).referrer);
console.log(new Request("http://a/", { referrer: "about:client" }).referrer);
const u = new Request(new URL("http://b.com/x?y"));
console.log(u.url);
const h = new Request("http://a/", { headers: { "X-A": "1", "x-b": "2" } });
console.log(h.headers.get("x-a"), h.headers.get("X-B"), h.headers.has("content-type"));
const copy = new Request(h);
console.log(copy.url, copy.headers.get("x-a"), copy.headers !== h.headers);
const changed = new Request(s, { method: "patch" });
console.log(changed.method, changed.mode, changed.credentials, JSON.stringify(changed.referrer), JSON.stringify(changed.referrerPolicy));
console.log(Object.keys(Request.prototype).join(","));
