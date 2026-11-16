// a method's default runs in the parameter scope even when the call
// reaches the method on a receiver that is no instance of the class
// (the prototype): the closure it makes sees the outer `x`, the body's
// closure the body's own
var x = "outside";
var probeParams: any, probeBody: any;
class C {
  m(_ = (probeParams = function () {
    return x;
  })) {
    var x = "inside";
    probeBody = function () {
      return x;
    };
  }
}
C.prototype.m();
console.log(probeParams(), probeBody());

var probeGenParams: any, probeGenBody: any;
class G {
  *m(_ = (probeGenParams = function () {
    return x;
  })) {
    var x = "inside";
    probeGenBody = function () {
      return x;
    };
  }
}
G.prototype.m().next();
console.log(probeGenParams(), probeGenBody());
