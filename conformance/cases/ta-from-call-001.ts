// `from` / `of` on a concrete typed-array constructor are inherited from
// %TypedArray%; call / apply / bind pass the constructor the result is
// built with
const r1 = Int32Array.from.call(function () { return new Int8Array(3) }, [1, 2, 3])
console.log(r1.length, r1[0], r1 instanceof Int8Array)
const r2 = Int32Array.from.apply(function () { return new Int8Array(3) }, [[4, 5, 6]])
console.log(r2.length, r2[2])
const r3 = Int8Array.of.call(function (n: number) { return new Int8Array(n) }, 1, 2)
console.log(r3.length, r3[1])
const r4 = Float64Array.from.call(Float64Array, [1.5, 2.5])
console.log(r4.length, r4[0], r4 instanceof Float64Array)
const r5 = Uint8Array.of.call(Uint16Array, 7, 8, 9)
console.log(r5.length, r5 instanceof Uint16Array)
const mk = Int16Array.from.bind(Uint8Array)
console.log(mk([300, 1]).join(","))
try {
  Int32Array.from.call(undefined, [1])
} catch (e) {
  console.log("threw", (e as any).name)
}
try {
  Int32Array.of.call(function () { return {} }, 1)
} catch (e) {
  console.log("threw", (e as any).name)
}
// the static's own `.call` / `.apply` forms
console.log(Array.from.call(Array, [1, 2]).length)
console.log(Math.max.apply(null, [1, 2]))
