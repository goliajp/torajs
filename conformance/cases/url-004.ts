// a class of the program's own that is named URL, beside the global URL:
// its instances print as the plain objects they are, and only instances
// of the global class (and of the classes extending it, every
// specialization of a generic one included) print as URLs
const Local = class URL {
  n = 1;
  s = "local";
};
const own = new Local();
const u = new URL("https://a/b?k=v");

console.log(own);
console.log(u);
console.log([own, u]);
console.log({ own, u });
const anyOwn: any = own;
console.log(anyOwn);

class Boxed<T> extends URL {
  tag: T;
  constructor(url: string, tag: T) {
    super(url);
    this.tag = tag;
  }
}
class Wide<T> extends Boxed<T> {
  more = 2;
}
const bn = new Boxed<number>("https://n/", 1);
const bs = new Boxed<string>("https://s/", "t");
const w = new Wide<boolean>("https://w/", true);
console.log([bn, bs, w]);
const anyW: any = w;
console.log(anyW);
console.log(bs.tag, w.more, w.href);
