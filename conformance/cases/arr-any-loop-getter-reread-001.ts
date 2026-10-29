// an any[] summed by index in a loop whose cold arms may run script
// code with the array as `this`: a prototype getter reached by a NaN
// index grows the array, and a valueOf reached by the generic `+`
// grows it through the reference the getter kept. Every read after
// either must see the new length and the new data buffer.
let kept: any = null
Object.defineProperty(Array.prototype, 'NaN', {
  get() {
    kept = this
    for (let k = 0; k < 40; k = k + 1) this.push(k + 0.25)
    return 1000
  },
  configurable: true,
})
const bump = {
  valueOf() {
    if (kept !== null) for (let k = 0; k < 40; k = k + 1) kept.push(0.5)
    return 7
  },
}
const xs: any[] = []
for (let j = 0; j < 4; j = j + 1) xs.push(j + 0.5)
let total: any = 0
for (let i = 0; i < 200; i = i + 1) {
  const k = i === 50 ? NaN : i % xs.length
  total = total + xs[k]
  if (i === 51) total = total + bump
}
console.log(total, xs.length, xs[xs.length - 1])
