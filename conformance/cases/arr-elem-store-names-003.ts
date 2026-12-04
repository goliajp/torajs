// untyped arrows inserted by `toSpliced` into an array of
// `(s: string) => number` take that type and use the parameter as a string
const hs: ((s: string) => number)[] = [];
const h = hs.toSpliced(0, 0, (s) => s.length, (s) => s.charCodeAt(0));
console.log(h.length, h[0]("abcd"), h[1]("A"));
