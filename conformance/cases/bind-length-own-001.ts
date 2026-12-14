// a bound function's length counts only the target's own length
function bar() {}
Object.setPrototypeOf(bar, { length: 42 });
console.log(delete (bar as any).length, bar.length, Object.hasOwn(bar, "length"));
const b0: any = Function.prototype.bind.call(bar, null, 1);
console.log(b0.length);

function acc(a: any, b: any) {}
Object.defineProperty(acc, "length", { get: () => 5 });
console.log(acc.bind(null, 1).length);

function str(a: any) {}
Object.defineProperty(str, "length", { value: "3" });
console.log(str.bind(null).length);

function re(a: any, b: any, c: any) {}
delete (re as any).length;
Object.defineProperty(re, "length", { value: 7 });
console.log(re.length, re.bind(null, 1, 2).length);

// a proxy target answers through its getOwnPropertyDescriptor trap, then get
function px(a: any, b: any, c: any) {}
const log: string[] = [];
const logged: any = new Proxy(px, {
  getOwnPropertyDescriptor(t: any, k: any) {
    log.push("gopd:" + String(k));
    return Reflect.getOwnPropertyDescriptor(t, k);
  },
  get(t: any, k: any, r: any) {
    log.push("get:" + String(k));
    return Reflect.get(t, k, r);
  },
});
const bl: any = logged.bind(null, 1);
console.log(bl.length, log.join(","));

const hidden: any = new Proxy(px, {
  getOwnPropertyDescriptor(t: any, k: any) {
    return k === "length" ? undefined : Reflect.getOwnPropertyDescriptor(t, k);
  },
});
console.log(hidden.bind(null).length);

const throwing: any = new Proxy(px, {
  getOwnPropertyDescriptor(_t: any, k: any) {
    throw new Error("gopd " + String(k));
  },
});
try {
  throwing.bind(null);
  console.log("bound");
} catch (e: any) {
  console.log("threw", e.message);
}
