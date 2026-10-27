// `any` accumulator loops whose total turns from an int32 into a
// double and back: a double sum leaves the int lane as it was, so
// whatever reads the total after that (a later int add, a box on the
// way out, a reset to an int constant) must see the double, never the
// stale int.

function mixed(xs: any[]): void {
  let total: any = 0
  for (let i = 0; i < xs.length; i++) total = total + xs[i]
  console.log('mixed', total, typeof total)
}

// int, then a fraction, then ints again: the ints add as floats
function intThenDouble(): void {
  const xs: any[] = [1, 2, 3, 0.5, 4, 5, -0.5, 6]
  let total: any = 0
  for (let i = 0; i < xs.length; i++) {
    total = total + xs[i]
    console.log('step', i, total, Number.isInteger(total))
  }
}

// a reset to an int constant inside the loop after the total went double
function resetInLoop(): void {
  const xs: any[] = [10, 0.25, 7, 0.75, 3, 1, 2]
  let total: any = 100
  for (let i = 0; i < xs.length; i++) {
    if (i === 3) total = 5
    total = total + xs[i]
    console.log('reset', i, total)
  }
  console.log('reset out', total, total | 0)
}

// past int32 and back below it
function overflow(): void {
  const xs: any[] = [2147483000, 1000, -1000, 7, -2147483000, 3]
  let total: any = 0
  for (let i = 0; i < xs.length; i++) {
    total = total + xs[i]
    console.log('ovf', i, total, (total | 0) === total)
  }
  let neg: any = -2147483640
  const ns: any[] = [-10, 5, 5, -1]
  for (let i = 0; i < ns.length; i++) neg = neg + ns[i]
  console.log('neg', neg, (neg | 0) === neg)
}

// the total read as an int inside the loop after it went double
function readsInt(): void {
  const xs: any[] = [3, 4.5, 1, 2.5, 8]
  let total: any = 1
  let bits = 0
  for (let i = 0; i < xs.length; i++) {
    total = total + xs[i]
    bits = bits + (total | 0)
  }
  console.log('reads', total, bits)
}

// empty arrays, holes, non-numbers
function edges(): void {
  const empty: any[] = []
  let e: any = 0
  for (let i = 0; i < empty.length; i++) e = e + empty[i]
  console.log('empty', e, typeof e)
  let ed: any = 0.5
  for (let i = 0; i < empty.length; i++) ed = ed + empty[i]
  console.log('empty double', ed)
  const holes: any[] = [1, 2.5]
  holes[4] = 3
  let h: any = 0
  for (let i = 0; i < holes.length; i++) h = h + holes[i]
  console.log('holes', h)
  const strs: any[] = [1, 0.5, 'a', 2, null, true, undefined, 3]
  let s: any = 0
  for (let i = 0; i < strs.length; i++) s = s + strs[i]
  console.log('strs', s)
}

// a double known only at run time seeds the cell on the way in
function runtimeSeed(xs: any[]) {
  let t: any = process.argv.length * 1.5
  for (let i = 0; i < xs.length; i++) t = t + xs[i]
  console.log('runtime seed', t - process.argv.length * 1.5, typeof t)
}

const big: any[] = []
for (let i = 0; i < 1000; i++) big.push(i % 4 === 0 ? i + 0.5 : i)
mixed(big)
mixed([1, 2, 3])
mixed([0.5, 0.25])
intThenDouble()
resetInLoop()
overflow()
readsInt()
edges()
runtimeSeed([1, 2, 0.5])
runtimeSeed([])
