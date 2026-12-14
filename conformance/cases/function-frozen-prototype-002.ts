// the prototype is first read AFTER the lock
function mk(): any { return function sample(a: any) { return a; }; }
function t(fn: () => void): string {
  try { fn(); return "ok"; } catch (e: any) { return e.constructor.name; }
}
function attrs(f: any): string {
  const d: any = Object.getOwnPropertyDescriptor(f, "prototype");
  return "w=" + d.writable + " e=" + d.enumerable + " c=" + d.configurable;
}
for (const how of ["open", "noext", "sealed", "frozen"]) {
  const lock = (f: any) => {
    if (how === "frozen") Object.freeze(f);
    if (how === "sealed") Object.seal(f);
    if (how === "noext") Object.preventExtensions(f);
  };
  {
    const f = mk(); lock(f);
    const p = f.prototype;
    console.log(how, "read-after desc", attrs(f), p === f.prototype, p.constructor === f);
  }
  {
    const f = mk(); lock(f);
    const p = f.prototype; const o = {};
    console.log(how, "read-after define-other", t(() => Object.defineProperty(f, "prototype", { value: o })), f.prototype === p, attrs(f));
  }
  {
    const f = mk(); lock(f);
    const p = f.prototype; const o = {};
    console.log(how, "read-after assign", t(() => { f.prototype = o; }), f.prototype === p);
  }
  {
    const f = mk(); lock(f);
    const i = new f(1); const o = {};
    console.log(how, "new-after define-other", t(() => Object.defineProperty(f, "prototype", { value: o })), i instanceof f, attrs(f));
  }
  {
    const f = mk(); lock(f);
    console.log(how, "instanceof-after", ({}) instanceof f, t(() => Object.defineProperty(f, "prototype", { value: {} })), attrs(f));
  }
  {
    const f = mk(); lock(f);
    console.log(how, "props-map", t(() => Object.defineProperties(f, { prototype: { value: {} } })), attrs(f));
  }
  {
    const f = mk(); lock(f);
    console.log(how, "names", Object.getOwnPropertyNames(f).join(","), t(() => { delete f.prototype; }), "prototype" in f);
  }
  {
    const f = mk(); lock(f);
    console.log(how, "define-accessor", t(() => Object.defineProperty(f, "prototype", { get() { return 1; } })), attrs(f));
  }
}
function decl(a: number) { return a; }
Object.freeze(decl);
const dp = decl.prototype;
console.log(t(() => Object.defineProperty(decl, "prototype", { value: {} })), decl.prototype === dp, attrs(decl));
function open2(a: number) { return a; }
const o2 = {};
console.log(t(() => Object.defineProperty(open2, "prototype", { value: o2 })), open2.prototype === o2, attrs(open2));
(open2 as any).prototype = { z: 1 };
console.log((open2 as any).prototype.z, attrs(open2));
