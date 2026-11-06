// `super[k]` takes its base before the key is converted to a property
// key (§13.3.7.3), and a computed write converts the key only after
// the right-hand side has run
const log: string[] = [];
const proto = { p: 1 };
const proto2 = { p: -1 };
let obj: any = undefined;
const key = {
  toString() {
    log.push("key");
    Object.setPrototypeOf(obj, proto2);
    return "p";
  },
};
obj = {
  __proto__: proto,
  read() { return super[key]; },
  write() { super[key] = (log.push("rhs"), 5); return this.p; },
  incr() { return super[key]++; },
  compound() { return super[key] += 10; },
};
console.log(obj.read());
Object.setPrototypeOf(obj, proto);
console.log(obj.write(), log.join(","));
delete obj.p;
Object.setPrototypeOf(obj, proto);
console.log(obj.incr(), obj.p);
delete obj.p;
Object.setPrototypeOf(obj, proto);
console.log(obj.compound(), obj.p);
