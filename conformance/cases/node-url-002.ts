// node:url: domainToASCII / domainToUnicode run the host setter of a
// special URL ("" for an input that is no host), and format(URL,
// options) drops the parts the options leave out; the expected output
// is Node 26's; bun answers the same for these inputs
import url, { domainToASCII, domainToUnicode, format } from "node:url";

function show(f: () => any) {
  try {
    console.log(JSON.stringify(f()));
  } catch (e: any) {
    console.log(e.name, e.code, JSON.stringify(e.message));
  }
}

for (const d of [
  "Example.COM", "a b", "", "1.2.3.4", "0x7f.1", "[::1]", "[1::]", "[1:: ]", "a%41.com",
  "a/b", "a?b", "a#b", "a:80", "a@b", "a%2fb", "A_B", "a!b", "*", ".", "..", "a..b",
  "1.2.3.256", "a.0x100", "x".repeat(64),
]) {
  show(() => [domainToASCII(d), domainToUnicode(d)]);
}
show(() => (url.domainToASCII as any)());
show(() => (domainToUnicode as any)());

const u = new URL("http://u:p@a.com/x?q#h");
show(() => format(u));
show(() => format(u, { auth: false, search: false, fragment: false }));
show(() => format(u, { auth: 0, search: "", fragment: null }));
show(() => format(u, { unicode: true }));
show(() => format(u, 5));
show(() => format(new URL("a:b?#")));
show(() => format(new URL("a:b?#"), { search: false, fragment: false }));
show(() => format(new URL("file:///x?#"), { search: false, fragment: false }));
show(() => format(new URL("http://u@a.com:81/"), { auth: false }));
show(() => format(new URL("http://:p@a.com/"), { auth: false }));
show(() => url.format(5));
show(() => url.format(null));
