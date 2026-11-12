// An object literal stored into a binding another object literal
// initialized, its method or getter of another face than the first's,
// is stored as it is.
var called = 0;
var anyv: any = "x";
var thisValue = {
  toString() {
    called += 1;
    throw new RangeError("first");
  },
};
try {
  String(thisValue);
} catch (e) {
  console.log("first", e instanceof RangeError, called);
}
thisValue = {
  toString() {
    called += 1;
    return anyv + called;
  },
};
console.log(String(thisValue), `${thisValue}`, called);

var log: string[] = [];
var options = {
  get mode() {
    log.push("get mode");
    return "longest";
  },
  get padding() {
    log.push("get padding");
    return [];
  },
};
console.log(options.mode);
for (var mode of [undefined, "shortest", "strict"]) {
  options = {
    get mode() {
      log.push("get mode");
      return mode;
    },
    get padding() {
      log.push("unexpected get padding");
      return [];
    },
  };
  console.log(options.mode);
}
console.log(log.join(","));

var same = { m() { return 1; } };
same = { m() { return 2; } };
console.log(same.m());
