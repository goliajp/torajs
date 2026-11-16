// an async method's default closing over an outer name runs on the
// prototype and through call
class A {
  async m(f = () => tag) {
    return f();
  }
}
const tag = "t";
A.prototype.m().then(console.log);
A.prototype.m.call({}).then((v: any) => console.log(v + "c"));
