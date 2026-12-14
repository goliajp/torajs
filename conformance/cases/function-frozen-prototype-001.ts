function mk(): any { return function sample(a: any) { return a; }; }
function lock(f: any, how: string) {
  if (how === "frozen") Object.freeze(f);
  if (how === "sealed") Object.seal(f);
  if (how === "noext") Object.preventExtensions(f);
}
function attrs(f: any): string {
  const d: any = Object.getOwnPropertyDescriptor(f, "prototype");
  if (d === undefined) return "none";
  return "w=" + d.writable + " e=" + d.enumerable + " c=" + d.configurable;
}
function t(fn: () => void): string {
  try { fn(); return "ok"; } catch (e: any) { return e.constructor.name; }
}
for (const how of ["open", "noext", "sealed", "frozen"]) {
  for (const touch of ["untouched", "read-before", "set-before"]) {
    {
      const f = mk();
      const before = touch === "read-before" ? f.prototype : null;
      if (touch === "set-before") f.prototype = { mine: 1 };
      lock(f, how);
      console.log(how, touch, "desc", attrs(f));
    }
    {
      const f = mk();
      if (touch === "read-before") f.prototype;
      if (touch === "set-before") f.prototype = { mine: 1 };
      lock(f, how);
      const o = {};
      console.log(how, touch, "define-other", t(() => Object.defineProperty(f, "prototype", { value: o })), f.prototype === o, attrs(f));
    }
    {
      const f = mk();
      if (touch === "read-before") f.prototype;
      if (touch === "set-before") f.prototype = { mine: 1 };
      lock(f, how);
      const cur = f.prototype;
      console.log(how, touch, "define-same", t(() => Object.defineProperty(f, "prototype", { value: cur })), f.prototype === cur, attrs(f));
    }
    {
      const f = mk();
      if (touch === "read-before") f.prototype;
      if (touch === "set-before") f.prototype = { mine: 1 };
      lock(f, how);
      const o = {};
      console.log(how, touch, "reflect", Reflect.defineProperty(f, "prototype", { value: o }), f.prototype === o);
    }
    {
      const f = mk();
      if (touch === "read-before") f.prototype;
      if (touch === "set-before") f.prototype = { mine: 1 };
      lock(f, how);
      const o = {};
      console.log(how, touch, "assign", t(() => { f.prototype = o; }), f.prototype === o);
    }
    {
      const f = mk();
      if (touch === "read-before") f.prototype;
      if (touch === "set-before") f.prototype = { mine: 1 };
      lock(f, how);
      console.log(how, touch, "define-writable", t(() => Object.defineProperty(f, "prototype", { writable: false })), attrs(f));
    }
    {
      const f = mk();
      if (touch === "read-before") f.prototype;
      if (touch === "set-before") f.prototype = { mine: 1 };
      lock(f, how);
      const inst = new f(1);
      console.log(how, touch, "new", Object.getPrototypeOf(inst) === f.prototype, inst instanceof f, Object.isFrozen(f), Object.isSealed(f));
    }
  }
}
