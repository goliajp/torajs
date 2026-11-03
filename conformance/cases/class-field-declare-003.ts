// a `declare` field belongs to its own declaration: classes declared
// in a function, renamed apart from same-named ones or kept beside
// what they capture, still keep the parent's value
class B {
  x: number | string = "top";
}
class D extends B {
  declare x: string;
}
function f() {
  class B {
    x: number | string = "f";
  }
  class D extends B {
    declare x: string;
  }
  return new D();
}
function g() {
  class D extends B {
    declare x: string;
  }
  return new D();
}
console.log(new D().x, f().x, g().x, Object.keys(f()).join(","));

function captures(tag: string) {
  class P {
    x: number | string = tag;
  }
  class Q extends P {
    declare x: string;
  }
  return new Q();
}
const c = captures("a");
console.log(c.x, Object.keys(c).join(","));

const E = class extends (class {
  x: number | string = 3;
}) {
  declare x: number;
};
console.log(new E().x, Object.keys(new E()).join(","));
