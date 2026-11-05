// a closure made in a class's heritage writes the class scope's own
// name only where no scope between them binds the name again: class
// code is strict, so a block's `let`, `class`, function or catch
// parameter binds it for that block alone, while a `var` or a parameter
// covers the whole function; a class nested in the closure reaches the
// outer name from its members, and a class declared in it under the
// same name is a mutable binding of the closure's own scope. Such a
// write evaluates its value and then raises a TypeError once the class
// exists (§9.1.1.1.5 step 5)
class Base {}
let pending: (() => void) | undefined = undefined;
function later(f?: () => void): any {
  if (f) pending = f;
  else if (pending) pending();
  return Base;
}
const seen: string[] = [];
function probe(label: string, f: () => void): void {
  try {
    f();
    seen.push(label + " ok");
  } catch (e) {
    seen.push(label + " " + (e as Error).constructor.name);
  }
}
probe("block let", () => {
  class K extends later(() => {
    {
      let K = 0;
      K = 1;
    }
    K = 1 as any;
  }) {}
  later();
});
probe("block let only", () => {
  class K extends later(() => {
    {
      let K = 0;
      K = 1;
    }
  }) {}
  later();
});
probe("block class", () => {
  class K extends later(() => {
    if (pending) {
      class K {}
      void K;
    }
    K = 1 as any;
  }) {}
  later();
});
probe("block function", () => {
  class K extends later(() => {
    {
      function K() {}
      void K;
    }
    K = 1 as any;
  }) {}
  later();
});
probe("catch param", () => {
  class K extends later(() => {
    try {
      throw 0;
    } catch (K) {
      K = 1;
    }
    K = 1 as any;
  }) {}
  later();
});
probe("for let", () => {
  class K extends later(() => {
    for (let K = 0; K < 1; K++) {}
    K = 1 as any;
  }) {}
  later();
});
probe("switch let", () => {
  class K extends later(() => {
    switch (seen.length) {
      default:
        let K = 0;
        K = 1;
    }
    K = 1 as any;
  }) {}
  later();
});
probe("inner function block let", () => {
  class K extends later(() => {
    function g() {
      {
        let K = 0;
        K = 1;
      }
      K = 1 as any;
    }
    g();
  }) {}
  later();
});
probe("nested var", () => {
  class K extends later(() => {
    {
      var K: any = 0;
    }
    K = 1;
  }) {}
  later();
});
probe("param", () => {
  class K extends later((K?: any) => {
    K = 1;
  }) {}
  later();
});
probe("nested class static", () => {
  class K extends later(() => {
    class In {
      static m() {
        K = 1 as any;
      }
    }
    In.m();
  }) {}
  later();
});
probe("nested class method", () => {
  class K extends later(() => {
    class In {
      m() {
        K = 1 as any;
      }
    }
    new In().m();
  }) {}
  later();
});
probe("nested class static block", () => {
  class K extends later(() => {
    class In {
      static {
        K = 1 as any;
      }
    }
    void In;
  }) {}
  later();
});
probe("nested class expression", () => {
  class K extends later(() => {
    const In = class {
      static m() {
        K = 1 as any;
      }
    };
    In.m();
  }) {}
  later();
});
probe("nested class same name", () => {
  class K extends later(() => {
    class K {
      static m() {
        return 1;
      }
    }
    K.m();
    K = 1 as any;
  }) {}
  later();
});
console.log(seen.join("\n"));
