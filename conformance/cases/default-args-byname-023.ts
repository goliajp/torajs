// a generator method's default closing over an outer name runs on the
// prototype, through call, on an any receiver and detached
const tag = "t";
class G {
  *m(f = () => tag) {
    yield f();
  }
}
console.log(G.prototype.m().next().value, G.prototype.m.call({}).next().value);
console.log((new G() as any).m().next().value);
const gm = G.prototype.m;
console.log(gm().next().value);
