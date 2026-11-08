// the URL attribute setters: each runs the URL parser over the URL from
// its own state, ignores a value it cannot use, and only `href` throws
const u = new URL("https://user:pw@example.com:8080/a/b?q=1#top");

u.protocol = "http";
console.log(u.href);
u.protocol = "foo";
console.log(u.protocol);
u.username = "a b";
u.password = "p:w";
console.log(u.href, u.username, u.password);
u.host = "example.org:81";
console.log(u.host, u.hostname, u.port);
u.hostname = "[::1]";
console.log(u.href);
u.hostname = "x.test:99";
console.log(u.hostname);
u.port = "8080stuff";
console.log(u.port);
u.port = "80";
console.log(u.href);
u.port = "99999";
console.log(u.port);
u.pathname = "c/../d e";
console.log(u.pathname);
u.search = "x=1&y=a b";
console.log(u.search, u.href);
u.search = "";
console.log(JSON.stringify(u.search), u.href);
u.hash = "frag ment";
console.log(u.hash);
u.hash = "";
console.log(u.href);

u.href = "https://example.net/p?k=v#h";
console.log(u.href, u.origin, u.pathname);
try {
  u.href = "not a url";
} catch (e) {
  console.log(e instanceof TypeError, u.href);
}

// a URL without a host keeps its empty username, password and port
const m = new URL("mailto:someone@example.com");
m.username = "x";
m.port = "1";
m.pathname = "other";
m.host = "h";
console.log(m.href);

// a file URL takes a host but no port
const f = new URL("file:///tmp/x");
f.host = "server";
f.port = "21";
console.log(f.href);
f.protocol = "http";
console.log(f.protocol);

const s = new URL("sc://h/p");
s.protocol = "other";
s.pathname = "";
console.log(s.href);
s.hostname = "";
console.log(s.href, s.host === "");
console.log(String(u), `${u}`, JSON.stringify({ u }));
