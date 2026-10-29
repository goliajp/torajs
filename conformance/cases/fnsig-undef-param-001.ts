// an optional plain-function parameter left out or passed undefined
// holds the same undefined every reader of that slot tests for
type F = (x: number) => number
function inc(x: number): number { return x + 1 }
function dbl(x: number): number { return x * 2 }

function nullish(o?: F): number { const h = o ?? inc; return h(1) }
console.log(nullish(), nullish(undefined), nullish(dbl))

function strict(o?: F): string { return [o === undefined, o !== undefined, o == null].join(",") }
console.log(strict(), strict(undefined), strict(inc))

function kind(o?: F): string { return typeof o }
console.log(kind(), kind(undefined), kind(inc))

function optCall(o?: F): number { return o?.(7) ?? -1 }
console.log(optCall(), optCall(undefined), optCall(inc))

function dflt(o: F = inc): number { return o(5) }
console.log(dflt(), dflt(undefined), dflt(dbl))

function truthy(o?: F): number { if (o) return o(2); return -1 }
console.log(truthy(), truthy(undefined), truthy(inc))

function text(o?: F): string { return String(o) + "|" + `${o}` + "|" + (o + "") }
console.log(text(), text(undefined))

function two(o?: F, p?: F): string { return [o === undefined, p === undefined, typeof o, typeof p].join(",") }
console.log(two(), two(inc), two(undefined, inc), two(inc, undefined))

function captured(o?: F): () => number { return () => (o ?? dbl)(3) }
console.log(captured()(), captured(undefined)(), captured(inc)())

class C { m(o?: F): number { return (o ?? inc)(10) } }
console.log(new C().m(), new C().m(undefined), new C().m(dbl))

function shown(o?: F): void { console.log(o, [o], JSON.stringify({ a: o })) }
shown()
shown(undefined)

let n = 0
for (let i = 0; i < 100000; i++) n += nullish(i % 3 === 0 ? undefined : dbl)
console.log(n)

function nul(o: F | null): string { return [o == undefined, o === null, o === undefined, typeof o].join(",") }
console.log(nul(null), nul(inc))
