// ToPropertyDescriptor reads each field with HasProperty + Get, so a
// descriptor object inherits fields through its prototype chain
const OP: any = Object.prototype;

function show(o: any, k: string) {
  const d = Object.getOwnPropertyDescriptor(o, k) as any;
  if (d === undefined) {
    console.log(k, "absent");
    return;
  }
  console.log(
    k,
    "value" in d ? String(d.value) : "accessor",
    d.writable,
    d.enumerable,
    d.configurable,
    typeof d.get,
    typeof d.set,
  );
}

// value off Object.prototype, descriptor is Math
OP.value = "M";
const o1: any = {};
Object.defineProperty(o1, "p", Math);
show(o1, "p");
delete OP.value;

// enumerable off Object.prototype, descriptor is JSON
OP.enumerable = true;
const o2: any = {};
Object.defineProperty(o2, "p", JSON);
show(o2, "p");
delete OP.enumerable;

// configurable off Object.prototype, descriptor is an arguments object
OP.configurable = true;
const o3: any = {};
(function (..._a: any[]) {
  const args: any = arguments;
  Object.defineProperty(o3, "p", args);
})(1, 2);
show(o3, "p");
delete OP.configurable;

// writable off Error.prototype, descriptor is an Error instance
const EP: any = Error.prototype;
EP.writable = true;
const o4: any = {};
Object.defineProperty(o4, "p", new Error("e"));
show(o4, "p");
delete EP.writable;

// get off Object.prototype, descriptor is a Date
OP.get = function () {
  return "got";
};
const o5: any = {};
const date: any = new Date(0);
Object.defineProperty(o5, "p", date);
show(o5, "p");
console.log(o5.p);
delete OP.get;

// set off RegExp.prototype, descriptor is a RegExp
let seen = "";
const RP: any = RegExp.prototype;
RP.set = function (v: any) {
  seen = String(v);
};
const o6: any = {};
const re: any = new RegExp("x");
Object.defineProperty(o6, "p", re);
o6.p = "written";
console.log(seen);
show(o6, "p");
delete RP.set;

// value off a function's prototype chain: Function.prototype, then Object.prototype
OP.value = 7;
const o7: any = {};
Object.defineProperty(o7, "p", function () {});
show(o7, "p");
delete OP.value;

// a null-prototype descriptor inherits nothing
OP.value = "no";
const bare = Object.create(null);
bare.enumerable = true;
const o8: any = {};
Object.defineProperty(o8, "p", bare);
show(o8, "p");
delete OP.value;

// an inherited getter runs once per field, in the clause's order
const log: string[] = [];
const names = ["set", "get", "writable", "value", "configurable", "enumerable"];
// the descriptors installing them must not inherit them back
function nullProtoGetter(g: () => any): any {
  const d = Object.create(null);
  d.get = g;
  d.configurable = true;
  return d;
}
for (const n of names) {
  const d: any = nullProtoGetter(function () {
    log.push(n);
    return undefined;
  });
  Object.defineProperty(OP, n, d);
}
const o9: any = {};
const empty: any = {};
try {
  Object.defineProperty(o9, "p", empty);
} catch (e: any) {
  console.log("threw", e instanceof TypeError);
}
console.log(log.join(","));
for (const n of names) delete OP[n];

// own getters keep the same order
const log2: string[] = [];
const desc: any = {};
for (const n of ["set", "get", "value", "writable", "configurable", "enumerable"]) {
  Object.defineProperty(desc, n, {
    get() {
      log2.push(n);
      return n === "value" ? 1 : n === "get" || n === "set" ? undefined : true;
    },
    enumerable: true,
  });
}
const o10: any = {};
try {
  Object.defineProperty(o10, "p", desc);
} catch (e: any) {
  console.log("threw", e instanceof TypeError);
}
console.log(log2.join(","));

// a throwing inherited getter stops the read
const thrower: any = nullProtoGetter(function () {
  throw new RangeError("from value");
});
Object.defineProperty(OP, "value", thrower);
OP.writable = true;
const o11: any = {};
const d11: any = { enumerable: true };
try {
  Object.defineProperty(o11, "p", d11);
} catch (e: any) {
  console.log(e.constructor.name, e.message);
}
show(o11, "p");
delete OP.value;
delete OP.writable;

// plain descriptors are unchanged
const o12: any = {};
const d12 = { value: 3, enumerable: true };
Object.defineProperty(o12, "p", d12);
show(o12, "p");
Object.defineProperties(o12, { q: { value: 4, writable: true }, r: d12 });
show(o12, "q");
show(o12, "r");
