// a Boolean object's copy takes [[BooleanData]], not an own valueOf
const b: any = new Boolean(false);
b.valueOf = () => true;
const c: any = structuredClone(b);
console.log(c instanceof Boolean, Object.hasOwn(c, "valueOf"), Boolean.prototype.valueOf.call(c));
const t: any = new Boolean(true);
t.valueOf = () => false;
console.log(Boolean.prototype.valueOf.call(structuredClone(t)));
