// an interface field holding a generic function type, and a generic
// method signature in an interface
interface Box {
  map: <U>(f: (x: number) => U) => U[]
}
const b: Box = { map: f => [f(1), f(2)] }
console.log(b.map(x => x * 2), b.map(x => "s" + x))

interface Store {
  get<K>(k: K, fallback: number): number
  put?<V>(v: V): void
}
const st: Store = { get: (k, fallback) => (k === "a" ? 1 : fallback) }
console.log(st.get("a", 9), st.get(3, 9), st.put === undefined)
