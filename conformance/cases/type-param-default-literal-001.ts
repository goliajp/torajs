// a literal-type default under a constraint: the omitted argument is
// the literal's type, and the reference reads its member as a string
type M<K extends string = "a"> = { k: K };
const m: M = { k: "a" };
console.log(m.k, m.k.length, m.k + "!");
type N<V extends number = 1> = { n: V };
const n: N = { n: 1 };
console.log(n.n + 1);
