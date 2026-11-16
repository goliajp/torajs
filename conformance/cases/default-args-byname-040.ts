// a static method's defaults run on every way of reaching it
const tag = "t";
class C {
  static so(f = () => tag) {
    return f();
  }
  static sl(v = 5) {
    return v;
  }
}
const so = C.so;
console.log(C.so(), (C as any).so(), so(), C.sl(), (C as any).sl(), C.so.call(null));
