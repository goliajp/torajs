// a URL's searchParams read by destructuring or by a computed key
const u = new URL("https://example.com/?a=1&b=2");
const { searchParams } = u;
console.log(searchParams.get("a"), searchParams.size);
const v = new URL("https://example.com/?c=3");
console.log(v["searchParams"].get("c"));
searchParams.append("d", "4");
console.log(u.href);
