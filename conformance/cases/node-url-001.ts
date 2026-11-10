// node:url: the module's URL and URLSearchParams are the global classes,
// and the POSIX file URL conversions with their coded errors; the
// expected output is Node 26's (bun answers ERR_INVALID_URL_SCHEME for
// a string that is not a URL, where Node answers ERR_INVALID_URL, and
// answers "" where decoding the path throws Node's URIError)
import { URL, URLSearchParams, fileURLToPath, pathToFileURL } from "node:url";
import * as url from "url";

console.log(URL === globalThis.URL, URLSearchParams === globalThis.URLSearchParams);
console.log(url.URL === URL, url.default.URL === URL);
console.log(new URL("http://a.com/x?y=1").searchParams.get("y"));

function show(f: () => string) {
  try {
    console.log(JSON.stringify(f()));
  } catch (e: any) {
    console.log(e.name, e.code, JSON.stringify(e.message.replace(process.platform, "<platform>")));
  }
}

show(() => fileURLToPath("file:///a/b%20c/d"));
show(() => fileURLToPath(new URL("file:///a/b/")));
show(() => fileURLToPath("file:///%E2%82%AC/%25"));
show(() => fileURLToPath("file://localhost/etc/x"));
show(() => fileURLToPath("file:///a?q#h"));
show(() => fileURLToPath("FILE:///up"));
show(() => fileURLToPath("file:///a%2Fb"));
show(() => fileURLToPath("file:///a%2fb"));
show(() => fileURLToPath("http://x/a"));
show(() => fileURLToPath(new URL("https://x/a")));
show(() => fileURLToPath("file://host/a"));
show(() => fileURLToPath("nope"));
show(() => fileURLToPath("file:///%E2"));

show(() => pathToFileURL("/a/b c/#?%").href);
show(() => pathToFileURL("/a/b/").href);
show(() => pathToFileURL("/a/../b/./c//d/").href);
show(() => pathToFileURL("/a/€\t\n\r\\ ~").href);
show(() => pathToFileURL("/a\"<>`{}|^[]'!$&()*+,;=:@").href);
show(() => pathToFileURL("/\u0001\u007f😀\ud800").href);
show(() => pathToFileURL("/").href);
show(() => pathToFileURL("//x/y", { windows: false }).href);
console.log(pathToFileURL("rel/x").href === "file://" + process.cwd() + "/rel/x");
console.log(pathToFileURL("rel/x/").href === "file://" + process.cwd() + "/rel/x/");
console.log(pathToFileURL("").href === "file://" + process.cwd());
console.log(pathToFileURL("/a") instanceof URL);
console.log(fileURLToPath(pathToFileURL("/tmp/a b/%/€")));
