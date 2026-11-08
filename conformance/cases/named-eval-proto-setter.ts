// `__proto__: v` sets the prototype and gives v no name; the other
// `__proto__` member forms define an own property and do
var a: any = { __proto__: function () {} };
console.log(JSON.stringify(Object.getPrototypeOf(a).name));
var b: any = { "__proto__": () => 1 };
console.log(JSON.stringify(Object.getPrototypeOf(b).name));
var c: any = { __proto__: class {} };
console.log(JSON.stringify(Object.getPrototypeOf(c).name));
var d: any = { __proto__() {} };
console.log(Object.getOwnPropertyDescriptor(d, "__proto__")!.value.name);
var e: any = { ["__proto__"]: function () {} };
console.log(Object.getOwnPropertyDescriptor(e, "__proto__")!.value.name);
var f: any = { p: function () {}, q: class {} };
console.log(f.p.name, f.q.name);
