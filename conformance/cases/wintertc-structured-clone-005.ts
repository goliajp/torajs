// structuredClone: String objects made without spelling `new String`
class S extends String {}
const O = Object;
const made: any[] = [new Object("a"), Object.assign("b"), new S("d"), globalThis.Object("f"), new O("h")];
for (const v of made) {
  const c = structuredClone(v);
  console.log(typeof c, c instanceof String, c instanceof S, `${c}`, c.length, c === v);
}
const s: any = new String("ab");
s.toString = () => "zz";
console.log(String.prototype.valueOf.call(structuredClone(s)));
const nested = structuredClone({ w: new Object("xy"), n: new Object(1), b: new Object(false) });
console.log(typeof nested.w, nested.n instanceof Number, nested.b instanceof Boolean, `${nested.w}`, nested.n + 1, nested.b.valueOf());
