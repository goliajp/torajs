// a generator method still finds its home after the class binding is
// reassigned
class G { get x() { return "G.x"; } }
class H extends G {
  *g() { yield super.x; }
  m() { return super.x; }
}
const h = new H();
// @ts-ignore
H = null;
console.log(h.g().next().value, h.m());
