// A let declared in one clause of a switch and captured by a closure
// in another shares one binding across the whole case block. Entering
// at the later clause skips the declaration: the binding never gets a
// value, the closure is dropped without being called (or writes the
// uninitialized binding, which throws and is caught), and its box must
// still be released cleanly. A per-iteration `for (let …)` binding
// holding a substring view is boxed and released each round too.

type Ev = { id: number };

function skip(k: number): number {
  let f: (() => Ev) | null = null;
  switch (k % 2) {
    case 0:
      let x: Ev = { id: k };
      f = () => x;
      break;
    case 1:
      f = () => x;
  }
  return k % 2 === 0 && f !== null ? f().id : 0;
}

function writeSkipped(k: number): number {
  let ok = 0;
  switch (k % 2) {
    case 0:
      let x: Ev = { id: k };
      ok = x.id;
      break;
    case 1:
      const set = () => {
        x = { id: -k };
      };
      try {
        set();
      } catch (e) {}
  }
  return ok;
}

function views(text: string): string {
  const fs: (() => string)[] = [];
  for (let s = text.slice(0, 2); s.length < 5; s = text.slice(0, s.length + 1)) {
    fs.push(() => s);
  }
  let out = "";
  for (const f of fs) out += f() + ".";
  return out;
}

function round(n: number): string {
  let a = 0;
  let b = 0;
  let c = "";
  for (let k = 0; k < n; k++) {
    a += skip(k);
    b += writeSkipped(k);
    const v = views("abcdefg");
    if (k < 2) c += v;
  }
  Bun.gc(true);
  return a + " " + b + " " + c;
}

console.log(round(3));
console.log(round(100000));
