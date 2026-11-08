// a wrapper's clone holds its [[NumberData]] / [[BooleanData]], not what
// an own or patched valueOf answers (HTML StructuredSerializeInternal)
const n: any = new Number(3);
n.valueOf = () => 42;
const b: any = new Boolean(false);
b.valueOf = () => true;
const cn: any = structuredClone(n);
const cb: any = structuredClone(b);
console.log(Number.prototype.valueOf.call(cn), Boolean.prototype.valueOf.call(cb));
console.log(Object.hasOwn(cn, "valueOf"), Object.hasOwn(cb, "valueOf"));
const saved = Number.prototype.valueOf;
Number.prototype.valueOf = function () { return 7; };
const c2: any = structuredClone(new Number(5));
Number.prototype.valueOf = saved;
console.log(c2 instanceof Number, Number.prototype.valueOf.call(c2));
const bsaved = Boolean.prototype.valueOf;
Boolean.prototype.valueOf = function () { return true; };
const c3: any = structuredClone(new Boolean(false));
Boolean.prototype.valueOf = bsaved;
console.log(c3 instanceof Boolean, Boolean.prototype.valueOf.call(c3));
