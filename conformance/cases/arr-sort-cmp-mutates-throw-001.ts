// The array after a comparator throws, and the write-back that fails
// because the comparator froze, sealed or locked the array.
let a: number[] = [5, 3, 8, 1, 9, 2];
let n = 0;
try {
  a.sort((x: number, y: number): number => {
    n++;
    if (n === 4) { a.pop(); throw new Error("stop"); }
    return x - y;
  });
} catch (e) {
  console.log("throw", (e as Error).message, JSON.stringify(a));
}

let f: number[] = [5, 3, 8, 1];
let done = false;
try {
  f.sort((x: number, y: number): number => {
    if (!done) { done = true; Object.freeze(f); }
    return x - y;
  });
} catch (e) {
  console.log("freeze", e instanceof TypeError, JSON.stringify(f));
}

let s: number[] = [5, 3, 8, 1];
done = false;
try {
  s.sort((x: number, y: number): number => {
    if (!done) { done = true; s.pop(); s.pop(); Object.seal(s); }
    return x - y;
  });
} catch (e) {
  console.log("seal", e instanceof TypeError, JSON.stringify(s));
}

let p: number[] = [5, 3, 8, 1];
done = false;
try {
  p.sort((x: number, y: number): number => {
    if (!done) { done = true; p.pop(); Object.preventExtensions(p); }
    return x - y;
  });
} catch (e) {
  console.log("prevent", e instanceof TypeError, JSON.stringify(p));
}

let l: number[] = [5, 3, 8, 1];
done = false;
try {
  l.sort((x: number, y: number): number => {
    if (!done) { done = true; l.length = 1; Object.defineProperty(l, "length", { writable: false }); }
    return x - y;
  });
} catch (e) {
  console.log("length-ro", e instanceof TypeError, JSON.stringify(l));
}

let h: number[] = [5, 3, 8, 1];
delete h[2];
Object.seal(h);
try {
  h.sort((x: number, y: number): number => x - y);
  console.log("sealed-holes", JSON.stringify(h));
} catch (e) {
  console.log("sealed-holes", e instanceof TypeError, JSON.stringify(h), 2 in h, 3 in h);
}
