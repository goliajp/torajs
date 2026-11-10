// the default import keeps a URL's search params intact
import url from "node:url";

const u = new URL("http://a.test/?x=1&y=2");
console.log(u.searchParams.toString(), typeof url);

const queries = ["?a=1", "?a=1&b=2&c=3", "?k=v&k=w", "?e=&=f&g", "?sp=a+b&pct=%41%20c", "?&&x=1&&", ""];
for (const q of queries) {
  const v = new URL("http://b.test/p" + q);
  const sp = v.searchParams;
  console.log(JSON.stringify(q), sp.toString(), [...sp.keys()].join(","), [...sp.values()].join(","), sp.size);
}

const w = new URL("http://c.test/?x=1&y=2");
w.searchParams.append("z", "3");
w.searchParams.set("x", "9");
console.log(w.href, w.searchParams.get("y"));

console.log(url.format(new URL("http://d.test/a?q=1#h"), { fragment: false }));
console.log(url.parse("http://e.test/?m=1&n=2").query);
try {
  url.format(5 as any);
} catch (e) {
  console.log(String(e));
}
