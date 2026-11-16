// the same parameter-scope default on class expressions, method and
// generator method, called on the prototype
var x = "outside";
var p1: any, b1: any, p2: any, b2: any;
const C = class {
  m(_ = (p1 = function () {
    return x;
  })) {
    var x = "inside";
    b1 = function () {
      return x;
    };
  }
};
C.prototype.m();
console.log(p1(), b1());
const G = class {
  *m(_ = (p2 = function () {
    return x;
  })) {
    var x = "inside";
    b2 = function () {
      return x;
    };
  }
};
G.prototype.m().next();
console.log(p2(), b2());
