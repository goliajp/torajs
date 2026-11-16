// a class's own method reached by name, once the program writes its
// prototype, still fills its defaults: a missing argument, a written
// undefined, and a default that is no literal
class S {
  m(k: number, v: number[] = []): number {
    return k + v.length;
  }
  put(k: number, v = 5): number {
    return k + v;
  }
}
const s = new S();
Reflect.defineProperty(S.prototype, "m", { enumerable: true });
Reflect.defineProperty(S.prototype, "put", { enumerable: true });
console.log(s.m(1), s.m(2, undefined), s.m(3, [1, 2]));
console.log(s.put(1), s.put(1, undefined), s.put(1, 2));
