// a static method whose only raise is a computed super access: the
// TypeError / RangeError reaches the caller's catch

class A {
  static q(): number { return 1; }
  static get g(): number { throw new RangeError("get"); }
  static set s(v: number) { throw new RangeError("set " + v); }
}

class B extends A {
  static call(k: string): number {
    return super[k]();
  }
  static read(k: string): number {
    return super[k];
  }
  static write(k: string): number {
    super[k] = 5;
    return 1;
  }
  static bump(k: string): number {
    super[k]++;
    return 1;
  }
}

try {
  B.call("nope");
  console.log("no throw");
} catch (e) {
  console.log("call", e instanceof TypeError);
}
try {
  B.read("g");
  console.log("no throw");
} catch (e) {
  console.log("read", e instanceof RangeError);
}
try {
  B.write("s");
  console.log("no throw");
} catch (e) {
  console.log("write", e instanceof RangeError);
}
try {
  B.bump("g");
  console.log("no throw");
} catch (e) {
  console.log("bump", e instanceof RangeError);
}

function viaFn(): number {
  B.call("q");
  B.call("nope");
  return 2;
}
try {
  console.log(viaFn());
} catch (e) {
  console.log("fn", e instanceof TypeError);
}
console.log("end");
