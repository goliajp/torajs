// The same generic class twice side by side in another generic class
// binds both type parameters through it.
class Box<T> { v: T; constructor(v: T) { this.v = v; } }
class Pair<K, V> {
  k: Box<K>;
  v: Box<V>;
  constructor(k: K, v: V) { this.k = new Box(k); this.v = new Box(v); }
}
function first<K, V>(p: Pair<K, V>): K { return p.k.v; }
function second<K, V>(p: Pair<K, V>): V { return p.v.v; }
function swap<K, V>(p: Pair<K, V>): Pair<V, K> { return new Pair(p.v.v, p.k.v); }
const p = new Pair(1, "one");
console.log(first(p) + 1, second(p).toUpperCase());
const q = swap(p);
console.log(q.k.v.length, q.v.v * 3, first(q), second(q));
const r = swap(new Pair<string, boolean>("s", true));
console.log(first(r) ? "yes" : "no", second(r) + "!");
