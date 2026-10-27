// Two nested functions of one body: one reads `this` and an outer
// local, the other reads `arguments`. Each keeps its own meaning.
function outer(base: number) {
  function self(this: any) {
    return [typeof this, base];
  }
  function count(...xs: number[]) {
    return arguments.length + xs.length;
  }
  console.log(JSON.stringify(self()), count(1, 2));
  const o = { self, base };
  console.log(JSON.stringify(o.self()));
}
outer(3);
class C {
  run(k: number) {
    const tag = "c" + k;
    function label(this: any) {
      return typeof this + ":" + tag;
    }
    function argc() {
      return arguments.length;
    }
    return label() + " " + argc(1, 2, 3);
  }
}
console.log(new C().run(4));
