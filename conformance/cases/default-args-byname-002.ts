// a class method's default belongs to that method: a Map's set with a
// written undefined stores undefined, and the class's own set still
// takes its default for a missing or undefined argument
class Store {
  v = 0;
  set(k: number, v = 5) {
    this.v = k + v;
    return this;
  }
}
const m = new Map();
m.set(1, undefined);
m.set(2);
console.log(m.get(1), m.has(1), m.get(2), m.has(2), m.size);
const st = new Store();
console.log(st.set(1).v, st.set(1, undefined).v, st.set(1, 2).v);
