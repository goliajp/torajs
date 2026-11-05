// A `let` split loop whose variable is written from a nested function:
// a function declaration in the body, a class member (method, ctor,
// static block, static method, field arrow, class expression), an
// object method.
// Writes that land on a different binding of the same name (an inner
// `let p`, a closure parameter `p`) leave the loop variable as it is.
const src = ["ab", "c", "def"].join(",");

const decl: string[] = [];
for (let p of src.split(",")) {
  function g() {
    p = p + "#";
  }
  g();
  decl.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("fn decl", decl.join(" "));

const cls: string[] = [];
for (let p of src.split(",")) {
  class W {
    wrap(s: string) {
      p = s + p + s;
    }
  }
  new W().wrap("*");
  cls.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("class method", cls.join(" "));

const ctor: string[] = [];
for (let p of src.split(",")) {
  class V {
    constructor() {
      p = "<" + p;
    }
  }
  new V();
  ctor.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("class ctor", ctor.join(" "));

const statics: string[] = [];
for (let p of src.split(",")) {
  class S {
    static {
      p = p + "%";
    }
    static bump() {
      p = "=" + p;
    }
  }
  S.bump();
  statics.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("class static", statics.join(" "));

const field: string[] = [];
for (let p of src.split(",")) {
  class F {
    set = (v: string) => {
      p = v + p;
    };
  }
  new F().set("&");
  field.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("class field arrow", field.join(" "));

const expr: string[] = [];
for (let p of src.split(",")) {
  const E = class {
    run() {
      p = p + "@";
    }
  };
  new E().run();
  expr.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("class expr", expr.join(" "));

const objm: string[] = [];
for (let p of src.split(",")) {
  const o = {
    set(v: string) {
      p = v;
    },
  };
  o.set("^" + p);
  objm.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("object method", objm.join(" "));

const shadow: string[] = [];
for (let p of src.split(",")) {
  {
    let p = "inner";
    p = p + "!";
    shadow.push(p);
  }
  shadow.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("inner let", shadow.join(" "));

const param: string[] = [];
for (let p of src.split(",")) {
  const f = (p: string) => {
    p = p + "?";
    return p;
  };
  param.push(f("q"), p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("closure param", param.join(" "));

const fnParam: string[] = [];
for (let p of src.split(",")) {
  function h(p: string): number {
    p = p + p;
    return p.length;
  }
  fnParam.push(h(p) + ":" + p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("fn param", fnParam.join(" "));
