// URLSearchParams: its methods over the name-value list, the list of a
// URL kept in step with the URL's query both ways, and how it prints
const p = new URLSearchParams("?a=1&b=x+y&a=2&c&=e&%zz=%41");
console.log(p.toString(), p.size);
console.log(p.get("a"), p.get("missing"), p.getAll("a"), p.has("c"), p.has("a", "2"), p.has("a", "3"));
p.append("d", "é w&=");
p.set("a", "3");
console.log(p.toString());
p.delete("b");
p.delete("a", "nope");
p.delete("c", "");
console.log(p.toString(), p.size);
p.append("b", "2");
p.append("a", "1");
p.sort();
console.log(p.toString());
for (const [k, v] of p) {
  console.log(k, v);
}
console.log([...p.keys()], [...p.values()]);
for (const e of p.entries()) {
  console.log(e[0] + "=" + e[1]);
}
p.forEach((value, key, parent) => {
  console.log(key, value, parent === p);
});
console.log(String(p), `${p}`, p + "!");

const empty = new URLSearchParams();
console.log(empty.toString() === "", empty.size, empty.get("x"));
empty.append("k", "v");
console.log(empty.toString());

// the URL's list, the same object every time
const u = new URL("https://example.com/path?q=1&r=a+b#frag");
const sp = u.searchParams;
console.log(sp === u.searchParams, sp.get("r"), sp.size);
sp.append("s", "~ x");
console.log(u.href, u.search);
sp.delete("q");
console.log(u.search);
u.search = "?z=9";
console.log(sp.get("z"), sp.has("r"), sp.toString());
u.href = "https://example.com/?h=1&h=2";
console.log(sp.getAll("h"));
sp.delete("h");
console.log(u.href, JSON.stringify(u.search));
sp.set("n", "1");
console.log(u.href);
u.hash = "x";
sp.sort();
console.log(u.href);

// printing
const show = new URLSearchParams("a=1&a=2&q=it's&d=say \"hi\"&n=x%0Ay&u=%C3%A9");
console.log(show);
console.log(new URLSearchParams());
console.log([show]);
console.log({ a: { b: show } });
console.log({ a: { b: { c: show } } });
console.log(new URLSearchParams("x"), 5);
console.log(u);
const anyP: any = new URLSearchParams("k=v");
console.log(anyP);

// the other forms of the constructor's init
const rec = { x: "1", "y z": "2", é: "~", 7: "n" };
console.log(new URLSearchParams(rec).toString());
console.log(new URLSearchParams({ b: "2", a: "1" }).toString());
console.log(new URLSearchParams([["a", "b"], ["c", "d"]]).toString());
const pairs: string[][] = [["k", "v w"]];
console.log(new URLSearchParams(pairs).get("k"));
try {
  new URLSearchParams([["a"]]);
} catch (e) {
  console.log(e instanceof TypeError);
}
const copy = new URLSearchParams(p);
copy.append("extra", "1");
console.log(p.has("extra"), copy.has("extra"), copy.size === p.size + 1);
console.log(new URLSearchParams(u.searchParams).toString());
