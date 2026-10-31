// A field instantiating its own class with another, longer but finite
// argument is an instantiation of its own, laid out like any other;
// only an argument that contains the current one grows.
class P<T> { v: T; alt: P<string> | null;
  constructor(v: T) { this.v = v; this.alt = null; } }
const p = new P<number>(4);
p.alt = new P<string>("longer");
console.log(p.v + 1, p.alt.v.length, p.alt.alt === null);
class N<T> { v: T; flag: N<boolean> | null;
  constructor(v: T) { this.v = v; this.flag = null; } }
const n = new N<number>(2);
n.flag = new N<boolean>(true);
n.flag.flag = new N<boolean>(false);
console.log(n.v, n.flag.v, n.flag.flag.v, n.flag.flag.flag);
class Q<T> { v: T; pair: Q<[T, T]> | null; constructor(v: T) { this.v = v; this.pair = null; } }
const q = new Q<boolean>(true);
q.pair = new Q<[boolean, boolean]>([true, false]);
console.log(q.v, q.pair.v[1]);
