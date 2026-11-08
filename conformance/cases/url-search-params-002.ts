// URLSearchParams cases from the web-platform-tests url/ directory
// (urlencoded-parser, urlsearchparams-sort, -stringifier, -delete and
// -has), each printed instead of asserted
function pairsOf(p: URLSearchParams): string {
  const out: string[] = [];
  for (const [k, v] of p) {
    out.push(JSON.stringify(k) + ":" + JSON.stringify(v));
  }
  return out.join(" ");
}

const parsed = [
  "test", "﻿test=﻿", "%EF%BB%BFtest=%EF%BB%BF", "%EF%BF%BF=%EF%BF%BF", "%FE%FF",
  "%FF%FE", "†&†=x", "%C2", "%C2x", "_charset_=windows-1252&test=%C2x", "", "a", "a=b", "a=",
  "=b", "&", "&a", "a&", "a&a", "a&b&c", "a=b&c=d", "a=b&c=d&", "&&&a=b&&&&c=d&",
  "a=a&a=b&a=c", "a==a", "a=a+b+c+d", "%=a", "%a=a", "%a_=a", "%61=a", "%61+%4d%4D=",
  "id=0&value=%", "b=%2sf%2a", "b=%2%2af%2a", "b=%%2a",
];
// the input not printed: bun reads `%%` in a printed string as a
// format directive
parsed.forEach((input, i) => {
  console.log(i, pairsOf(new URLSearchParams(input)));
});

const sorted = [
  "z=b&a=b&z=a&a=a", "�=x&￼&�=a", "ﬃ&🌈", "é&e�&é",
  "z=z&a=a&z=y&a=b&z=x&a=c&z=w&a=d&z=v&a=e&z=u&a=f&z=t&a=g", "bbb&bb&aaa&aa=x&aa=y",
  "z=z&=f&=t&=x", "a🌈&a💩",
];
for (const input of sorted) {
  const p = new URLSearchParams(input);
  p.sort();
  const url = new URL("?" + input, "https://example/");
  url.searchParams.sort();
  console.log(pairsOf(p), pairsOf(new URLSearchParams(url.search)) === pairsOf(p));
}
const bare = new URL("http://example.com/?");
bare.searchParams.sort();
console.log(bare.href, JSON.stringify(bare.search));

const s = new URLSearchParams();
for (const [n, v] of [["a", "b c"], ["a b", "c"], ["a", ""], ["", "b"], ["", ""], ["a", "b+c"],
  ["a+b", "c"], ["=", "a"], ["b", "="], ["&", "a"], ["b", "&"], ["a", "*-._"], ["*-._", "c"],
  ["a", "b%c"], ["a%b", "c"], ["a", "b\0c"], ["a\0b", "c"], ["a", "b💩c"],
  ["a💩b", "c"], ["a\nb", "c\rd"], ["e\n\rf", "g\r\nh"], ["lone", "\uD800x"]]) {
  s.append(n, v);
}
console.log(s.toString());
console.log(JSON.stringify(s.get("lone")));
for (const input of ["a=b&c=d&&e&&", "a = b &a=b&c=d%20", "a=&a=b", "b=%2sf%2a", "b=%2%2af%2a", "b=%%2a", "id=0&value=%"]) {
  console.log(new URLSearchParams(input).toString());
}
const linked = new URL("http://www.example.com/?a=b,c");
console.log(linked.toString(), linked.searchParams.toString());
linked.searchParams.append("x", "y");
console.log(linked.toString(), linked.searchParams.toString());

let d = new URLSearchParams("a=a&b=b&a=a&c=c");
d.delete("a");
console.log(d + "");
d = new URLSearchParams("a=a&=&b=b&c=c");
d.delete("");
console.log(d + "");
const all = new URL("http://example.com/?param1&param2");
all.searchParams.delete("param1");
all.searchParams.delete("param2");
console.log(all.href, JSON.stringify(all.search));
const opaque = new URL("data:space    ?test#test");
console.log(opaque.searchParams.has("test"));
opaque.searchParams.delete("test");
console.log(opaque.href, opaque.pathname, JSON.stringify(opaque.search));
const two = new URLSearchParams();
two.append("a", "b");
two.append("a", "c");
two.append("b", "c");
two.append("b", "d");
two.delete("b", "c");
two.delete("a", undefined);
console.log(two.toString());
const h = new URLSearchParams("a=b&a=d&c&e&");
console.log(h.has("a", "b"), h.has("a", "c"), h.has("a", "d"), h.has("e", ""), h.has("a", undefined));
const size = new URLSearchParams("a=1&b=2&a=3");
console.log(size.size);
size.delete("a");
console.log(size.size);
