// The global URL class: parsing, relative resolution, the component
// getters, the static helpers and the string conversions.

function show(u: URL): void {
  console.log(u.href);
  console.log(
    [u.protocol, u.username, u.password, u.host, u.hostname, u.port].join(" | "),
  );
  console.log([u.pathname, u.search, u.hash, u.origin].join(" | "));
}

show(new URL("https://user:pw@Example.COM:8080/a/../b/./c?q=1&r=a b#frag"));
show(new URL("HTTP://example.com:80/"));
show(new URL("https://example.com:443"));
show(new URL("ws://h:81/x"));
show(new URL("file:///C:/Users/me/a%20b.txt"));
show(new URL("file://server/share/x"));
show(new URL("http://[::1]:3000/p"));
show(new URL("http://[2001:db8:0:0:0:0:0:1]/"));
show(new URL("http://0x7f.1/"));
show(new URL("mailto:someone@example.com"));
show(new URL("data:text/plain,hello world"));
show(new URL("blob:https://example.com:443/uuid"));
show(new URL("http://h/ä?ö#ü"));
show(new URL("http://h/%7Efoo/%zz/\u00e9"));
show(new URL("  http://h/trim\t\n  "));
show(new URL("http://h/a\\b\\c"));

// relative resolution
const base = new URL("http://example.org/a/b/c?x#y");
for (const rel of ["d", "./d", "../d", "../../../d", "/d", "?z", "#w", "//other/p", "", "https:x"]) {
  console.log(JSON.stringify(rel), "->", new URL(rel, base.href).href);
}
console.log(new URL("d", "http://example.org/a/").href);

// failures throw a TypeError
for (const bad of ["", "nope", "/rel", "http://", "http://a:99999/", "http://[1::2::3]/", "http://1.2.3.256/"]) {
  try {
    new URL(bad);
    console.log("parsed", JSON.stringify(bad));
  } catch (e) {
    console.log(JSON.stringify(bad), e instanceof TypeError, (e as Error).name);
  }
}
try {
  new URL("x", "not a base");
} catch (e) {
  console.log("bad base", e instanceof TypeError);
}

// canParse / parse
console.log(URL.canParse("https://a"), URL.canParse("a"), URL.canParse("a", "https://b/"));
console.log(URL.parse("nope") === null, URL.parse("/q", "https://b/x")?.href);
console.log(URL.parse("https://b/") instanceof URL);

// string conversions
const u = new URL("https://example.com/path?q=1");
console.log(String(u), `${u}`, u.toString(), u.toJSON());
console.log(JSON.stringify(u), JSON.stringify({ u, n: 1 }));
console.log(u instanceof URL, typeof URL);

// a URL as the input or base reads as its href
const rel = new URL("../x?y", u);
console.log(rel.href, new URL(u).href, new URL(u, "https://other/").href);
console.log(URL.canParse(u), URL.canParse("q", u), URL.parse("/z", u)?.href, URL.parse(rel)?.href);

// printing, as bun prints a URL
console.log(u);
console.log("u =", u, 2);
console.log(new URL("https://user:pw@Example.COM:8080/a?q=1&r=a+b&e#f"));
console.log(new URL("https://h/it's?k=%27q%22&n=%0A&t=%09&bs=%5C&z&=v"));
console.log(
  new URL(
    "https://h/?aaaaaaaaaaaaaaaaaaaa=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb&cccccccccccccccc=dddddddddddddddddddd&e=f",
  ),
);
console.log(new URL("file:///tmp/x"), new URL("blob:https://a:1/x"));
function shown(s: string): void {
  console.info(new URL(s));
}
shown("mailto:me@example.com");
