// A decoder constructed through its instance takes any label the
// standard knows (Encoding §8.2): the class reached from a decoder's
// `constructor`, its prototype or its `__proto__`, never by name, with
// a label computed at run time.
const cp1252 = ["windows", "1252"].join("-");
const be = "utf-" + ["16", "be"].join("");
const latin = new TextDecoder("latin1");
const a = new Uint8Array([0x41, 0x80, 0xe9, 0x9f]);
const b = new Uint8Array([0x00, 0x41, 0x20, 0xac, 0xd8, 0x3d, 0xde, 0x00]);
const show = (d: any, u: Uint8Array): void => {
  console.log(d.encoding, d.decode(u));
};
const C1: any = (latin as any).constructor;
show(new C1(cp1252), a);
show(new C1(be), b);
show(Reflect.construct(Object.getPrototypeOf(latin).constructor, [be]), b);
show(new (latin as any).__proto__.constructor(cp1252), a);
console.log(latin.encoding, latin.decode(a));
