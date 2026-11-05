// a URL the print site does not see as one: inside another value, in an
// any, behind a union. bun inserts the URL's block unchanged, never
// indented for the value around it.
const u = new URL("https://user:pw@example.com:8080/a/b?x=1&y=2#frag");
const plain = new URL("https://a/b");

const a: any = u;
console.log(a);

class Holder {
  name = "h";
  u: URL;
  constructor(u: URL) {
    this.u = u;
  }
}
console.log(new Holder(plain));

console.log(new Set([plain]));
console.log(new Map([["k", plain]]));
console.log(new Map([[plain, 1]]));
console.log([plain]);
console.log([plain, plain]);
console.log([[plain]]);

console.log(URL.parse("https://a/b"));
console.log(URL.parse("nope"));
const parsed: URL | null = URL.parse("https://a/c?q=1");
console.log(parsed);

console.log({ a: { plain } });
console.log({ a: { b: { plain } } });
console.log({ a: { b: { c: { plain } } } });
console.log([[[plain]]]);
console.log({ plain, n: 1 });

let either: URL | string = "s";
if (process.argv.length < 100) {
  either = plain;
}
console.log(either);
console.log("s", a, 1);

const long = new URL(
  "https://a/b?x=1&y=a+b&z&=e&q=%41%zz&k=%27q%22&k2=it%27s&more=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
);
console.log({ long });

class Tagged extends URL {
  extra = 1;
}
const t = new Tagged("https://a/");
console.log(t);
console.log({ t });
console.log(t.pathname, t.extra, t instanceof URL);

class Boxed<T> extends URL {
  tag: T;
  constructor(url: string, tag: T) {
    super(url);
    this.tag = tag;
  }
}
const g = new Boxed<number>("https://a/g?k=v", 1);
console.log(g);
console.log([g]);
console.log(g.tag, g.href);
