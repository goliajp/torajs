// Object.prototype / Function.prototype methods read off an object
// literal or a constructor name, called with an explicit receiver
console.log({}.toString.call([]))
console.log(({}).toString.call(null), ({}).toString.call(1))
const o = { a: 1 }
console.log(({}).hasOwnProperty.call(o, "a"), ({}).hasOwnProperty.call(o, "b"))
console.log(o.hasOwnProperty.call([1], "length"))
const a = [1, 2]
console.log(Object.hasOwnProperty.call(a, "length"), Array.hasOwnProperty.call([1], "0"))
console.log(Object.hasOwnProperty.call(Object, "keys"))
try {
  console.log(Object.toString.call({}))
} catch (e) {
  console.log("threw", (e as any).name)
}
console.log(typeof Object.toString.call(Object))
console.log(({ a: 1 }).valueOf.call(5) == 5, ({}).isPrototypeOf.call(Object.prototype, {}))
console.log(({}).propertyIsEnumerable.call({ a: 1 }, "a"), ({}).toLocaleString.call([1, 2]))
const t = ({}).toString.bind([1])
console.log(t())
// an object that declares the name keeps its own method
console.log(({ toString() { return "own" } }).toString.call(1))
// forms read off the prototype itself
console.log(Object.prototype.toString.call([]))
console.log(Object.prototype.hasOwnProperty.call({ a: 1 }, "a"))
console.log(Array.prototype.slice.call([1, 2, 3], 1).length)
console.log([].slice.call([1, 2, 3], 1).length)
