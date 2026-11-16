// Two closures share the box of a written number. One of them goes
// away first; the other still reads the binding through the box and
// sees every write made before.

function pair(start: number): () => number {
  let c = start;
  const inc = () => {
    c += 1;
    return c;
  };
  const get = () => c;
  inc();
  inc();
  return get;
}

function swapped(n: number): number {
  let total = 0;
  for (let k = 0; k < n; k++) {
    let c = k;
    let w = () => {
      c += 1;
      return c;
    };
    const r = () => c;
    w();
    w = () => 0;
    total += r() + w();
  }
  return total;
}

const g = pair(Date.now() < 0 ? 1 : 40);
console.log(g(), g());
console.log(swapped(3));
console.log(swapped(100000));
