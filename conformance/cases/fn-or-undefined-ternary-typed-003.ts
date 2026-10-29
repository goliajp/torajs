// A bare function and its fn object compare as the same function.
type F = (x: number) => number;
function inc(x: number): number { return x + 1; }
function dec(x: number): number { return x - 1; }
function id<T>(v: T): T { return v; }
const yes = Math.random() < 2;
const u: F | undefined = yes ? inc : undefined;
const a = id(u);
console.log(typeof a, a === inc, a !== inc, a === dec, a?.(41));
const v: F | null = yes ? inc : null;
const b = id(v);
console.log(typeof b, b === inc, b !== dec, b?.(41));
const w: F | undefined = yes ? undefined : inc;
const c = id(w);
console.log(c === inc, c === undefined);
const got = id(yes ? dec : undefined);
console.log(got === dec, got === inc, got?.(1));
