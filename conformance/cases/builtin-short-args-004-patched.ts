// A program that patches, binds or replaces a namespace's name gets
// exactly the arguments it wrote.
;(Object as any).freeze = function () { return "patched:" + arguments.length }
console.log((Object as any).freeze())
console.log(Object.freeze())
function k() { return "set:" + arguments.length }
;(Reflect as any).set = k
console.log(Reflect.set({}, "k"))
function f(Object: any) { return Object.isFrozen() }
console.log(f({ isFrozen() { return "param:" + arguments.length } }))
{
  const { Object } = { Object: { seal() { return "destr:" + arguments.length } } }
  console.log(Object.seal())
}
try { throw { stringify() { return "catch:" + arguments.length } } } catch (JSON) { console.log(JSON.stringify()) }
for (const Object of [{ create() { return "forof:" + arguments.length } }]) console.log(Object.create())
class Array { static from() { return "class:" + arguments.length } }
console.log(Array.from())
Object = { getPrototypeOf() { return "replaced:" + arguments.length } } as any
console.log(Object.getPrototypeOf())
