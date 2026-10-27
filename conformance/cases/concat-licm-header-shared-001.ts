// A loop-invariant concat is built once before the loop, and its length
// and encoding are read there too. The body hands the cell to an append
// that must copy (the loop still holds the cell), stores it into a ring
// and drops what it overwrites; none of that may change what the cell's
// header says.
function run(prefix: string, tail: string, n: number): number {
  const ring: string[] = ['', '', '', '']
  let total = 0
  for (let i = 0; i < n; i = i + 1) {
    const s = prefix + tail
    let t = s
    t += 'é€'
    ring[i & 3] = t
    total = total + s.charCodeAt(i % 4) + s.length * 1000 + t.charCodeAt(t.length - 1)
  }
  console.log(ring[0], ring[3].length)
  return total
}

console.log(run('ab', 'cd', 10))
console.log(run('a€', 'cd', 10))
console.log(run('', 'xyz', 7))
