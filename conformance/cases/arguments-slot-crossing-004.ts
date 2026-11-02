// A class-typed receiver held in an any, cast to a class whose method
// takes an optional parameter, holds an unrelated class whose
// same-named method reads `arguments`: the call counts only the
// arguments it wrote.
class R {
  m(b: number, c?: number) {
    return "R" + arguments.length + ":" + b;
  }
}
class T {
  m(b: number, c?: number) {
    return "T" + arguments.length + ":" + arguments[1];
  }
}
const held = new Map<string, any>();
held.set("t", new T());
held.set("r", new R());
console.log((held.get("t") as R).m(3));
console.log((held.get("t") as R).m(3, 4));
console.log((held.get("r") as R).m(5));
console.log((held.get("r") as T).m(6));
