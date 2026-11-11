// §13.15.2 / §6.2.5.6 PutValue step 5.d: a [[Set]] through a Super
// Reference that answers false throws only when the reference sits in
// strict code. An object literal method in a sloppy script fails
// silently; a class body, and a literal inside a "use strict" function,
// are strict and throw (bun 1.4.4 prints "no throw" for the last one).
Object.defineProperty(Object.prototype, "prop", { writable: false });
const o = {
  test() {
    super.prop = 14;
    return "sloppy objlit: silent";
  },
};
console.log(o.test(), Object.prototype.prop);
const k = "prop";
const o2 = {
  test() {
    super[k] = 15;
    super.prop++;
    ++super[k];
    return "sloppy objlit computed / update: silent";
  },
};
console.log(o2.test(), Object.prototype.prop);
class C {
  m() {
    super.prop = 16;
  }
  n() {
    super.prop++;
  }
}
try {
  new C().m();
  console.log("class set: no throw");
} catch (e) {
  console.log("class set:", e instanceof TypeError);
}
try {
  new C().n();
  console.log("class update: no throw");
} catch (e) {
  console.log("class update:", e instanceof TypeError);
}
function strictFn() {
  "use strict";
  const s = {
    test() {
      super.prop = 17;
    },
  };
  try {
    s.test();
    console.log("use strict objlit: no throw");
  } catch (e) {
    console.log("use strict objlit:", e instanceof TypeError);
  }
}
strictFn();
console.log(Object.prototype.prop);
