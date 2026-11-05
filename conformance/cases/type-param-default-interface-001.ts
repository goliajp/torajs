// an interface's type parameters with a constraint, a default, or both
interface Named<T extends object = {}> {
  name: string;
  extra: T;
}
const n: Named = { name: "n", extra: {} };
console.log(n.name, JSON.stringify(n.extra));
const m: Named<{ id: number }> = { name: "m", extra: { id: 7 } };
console.log(m.extra.id + 1);

interface Cell<V = number> {
  value: V;
  get(): V;
}
const c: Cell = {
  value: 41,
  get() {
    return this.value + 1;
  },
};
console.log(c.get() * 2);

// an interface extending a defaulted interface without arguments
interface Counter extends Cell {
  step: number;
}
const k: Counter = {
  value: 1,
  step: 2,
  get() {
    return this.value + this.step;
  },
};
console.log(k.get());
