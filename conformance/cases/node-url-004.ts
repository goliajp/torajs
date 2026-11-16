// a program's own top-level URL leaves the module's URL the global one
import url, { fileURLToPath, pathToFileURL } from "node:url";

const win = process.platform === "win32";

class URL {
  tag(): string {
    return "mine";
  }
}

console.log(new URL().tag());
console.log(fileURLToPath(win ? "file:///C:/tmp/a%20b.txt" : "file:///tmp/a%20b.txt"));
const u = new url.URL("https://user:pw@example.com:8080/p/a?q=1#h");
console.log(url.format(u));
console.log(url.format(u, { auth: false, search: false, fragment: false }));
console.log(fileURLToPath(new url.URL(win ? "file:///C:/etc/hosts" : "file:///etc/hosts")));
console.log(pathToFileURL("/tmp/x y").href);
console.log(u instanceof URL);
console.log(url.URL === URL);
console.log(u.href, u.pathname, u.port);
console.log(url.URL.canParse("nope"), url.URL.canParse("a:b"));
console.log(url.URL.name, url.URLSearchParams.name);
try {
  url.format(u, url.URL as any);
} catch (e: any) {
  console.log(e.code, e.message);
}
// the injected class prints and converts under the global name
console.log(url.URL);
console.log(String(url.URL));
