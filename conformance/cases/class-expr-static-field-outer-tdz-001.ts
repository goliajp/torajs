// §15.7.14: a class expression's static field initializers run before
// the binding it is assigned to is initialized, so reading that outer
// `let` there is a dead-zone read (a ReferenceError at run time). The
// class's own name, and a closure that reads the binding later, see
// the class. The error message never names a binding tr minted.

{
  class C {
    static field = C;
  }
  console.log(C.field === C);
}
{
  let C = class Inner {
    static field = Inner;
  };
  console.log(C.field === C);
}
{
  try {
    let C = class {
      static field = C;
    };
    console.log("no throw", C);
  } catch (e) {
    console.log(e instanceof ReferenceError, e.message.includes("__"));
  }
}
{
  try {
    let C = class {
      static field = eval("C");
    };
    console.log("no throw", C);
  } catch (e) {
    console.log(e instanceof ReferenceError, e.message.includes("__"));
  }
}
{
  let C = class {
    static field = () => C;
  };
  console.log(C.field() === C);
}
{
  class C {
    static field = () => C;
  }
  const D = C;
  C = null;
  console.log(D.field() === D);
}
{
  let C = class Inner {
    static field = () => eval("Inner");
  };
  const D = C;
  C = null;
  console.log(D.field() === D);
}
